/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.405008
+ Revised: 	2026/12/23 17:35:10.036396
*/

//! Installing a new version from inside the app (`application/updates.py`'s `UpdateInstall`).
//!
//! In a release build a release with its signed build can be installed: Install checks that the app folder can
//! be written, downloads the build into `<data>/updates/<version>/`, and checks it, on a thread of its own; then
//! Restart to update puts it in place of the running program, starts it, and quits the app the clean way (the
//! new version waits for this one to end). The restart is the user's to pick: one in the middle of a
//! registration would lose it. A version prepared but not yet installed is found again at the next start.

mod catch_up;
mod cleanup;
mod lifecycle;
mod report;
mod state;

pub use catch_up::CAUGHT_UP_FILE;
pub use state::{FailedUpdate, InstallPhase, InstallState, MB};

use crate::{
    ports::{FolderAccess, UpdateDownloader, UpdateError, UpdateInstaller, UpdateProblem, Watch},
    release::Release,
    version::{Version, version_or_none},
};
use bounty_board_core::StopSignal;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

const TARGET: &str = "bounty_board::update";
/// The download's thread.
pub const DOWNLOAD_THREAD: &str = "bounty-board-update-download";
/// The thread that deletes what earlier updates left.
pub const CLEANUP_THREAD: &str = "bounty-board-update-cleanup";
/// What the 0.x update helper wrote when it couldn't finish.
pub const RESULT_FILE: &str = "result.json";
/// What an installed copy writes before its setup runs, in the updates folder; the setup deletes it once it has
/// finished, so one still there at the next start means it stopped part-way.
pub const SETUP_NOTE: &str = "setup-note.json";
/// The log the setup writes, in the updates folder.
pub const SETUP_LOG: &str = "setup.log";
/// How long the shutdown waits for a download to stop.
pub const STOP_WAIT: Duration = Duration::from_secs(10);

type StateListener = Arc<dyn Fn() + Send + Sync>;

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts a named thread running the work given; Rust's own threads, or a test's that refuses.
pub type ThreadStarter = fn(&str, Box<dyn FnOnce() + Send>) -> std::io::Result<JoinHandle<()>>;

/// Starts `work` on a new thread called `name`, which logs to whatever the starting thread logs to.
fn start_thread(name: &str, work: Box<dyn FnOnce() + Send>) -> std::io::Result<JoinHandle<()>> {
    let dispatch = tracing::dispatcher::get_default(Clone::clone);
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || tracing::dispatcher::with_default(&dispatch, work))
}

struct Inner {
    downloader: Arc<dyn UpdateDownloader>,
    installer: Arc<dyn UpdateInstaller>,
    dir: PathBuf,
    current_version: String,
    current: Option<Version>,
    /// Set when the app shuts down: no download runs after it.
    stop: StopSignal,
    /// The running download's own stop, new for each: Cancel sets it, and the next download starts unstopped.
    download_stop: Mutex<StopSignal>,
    /// Set by Cancel: the download that ends cancelled goes back to nothing prepared, not to a failure.
    cancelled: AtomicBool,
    starting: Mutex<()>,
    thread: Mutex<Option<JoinHandle<()>>>,
    listeners: Mutex<Vec<StateListener>>,
    state: Mutex<InstallState>,
    stop_wait: Mutex<Duration>,
    start_thread: Mutex<ThreadStarter>,
}

/// Prepares and installs new versions; clones share everything.
#[derive(Clone)]
pub struct UpdateInstall(Arc<Inner>);

impl UpdateInstall {
    /// `updates_dir` is `<data>/updates`; a newer version an earlier run prepared there is ready at once.
    pub fn new(
        downloader: Arc<dyn UpdateDownloader>,
        installer: Arc<dyn UpdateInstaller>,
        updates_dir: &Path,
        current_version: &str,
    ) -> Self {
        let install = Self(Arc::new(Inner {
            downloader,
            installer,
            dir: updates_dir.to_path_buf(),
            current_version: current_version.to_owned(),
            current: version_or_none(current_version),
            stop: StopSignal::new(),
            download_stop: Mutex::new(StopSignal::new()),
            cancelled: AtomicBool::new(false),
            starting: Mutex::new(()),
            thread: Mutex::new(None),
            listeners: Mutex::new(Vec::new()),
            state: Mutex::new(InstallState::default()),
            stop_wait: Mutex::new(STOP_WAIT),
            start_thread: Mutex::new(start_thread),
        }));
        if let Some(pending) = install.pending() {
            *locked(&install.0.state) = pending;
        }
        install
    }

    /// The same, waiting `wait` rather than [`STOP_WAIT`] for a download to stop at shutdown.
    pub fn with_stop_wait(self, wait: Duration) -> Self {
        *locked(&self.0.stop_wait) = wait;
        self
    }

    /// The same, starting its threads (the download, the clean-up) with `start` rather than Rust's own.
    pub fn with_thread_starter(self, start: ThreadStarter) -> Self {
        *locked(&self.0.start_thread) = start;
        self
    }

    /// Starts `work` on a thread called `name`.
    fn start(&self, name: &str, work: Box<dyn FnOnce() + Send>) -> std::io::Result<JoinHandle<()>> {
        let start = *locked(&self.0.start_thread);
        start(name, work)
    }

    pub fn state(&self) -> InstallState {
        locked(&self.0.state).clone()
    }

    /// The folder new versions are prepared in.
    pub fn updates_dir(&self) -> &Path {
        &self.0.dir
    }

    /// Installing works only in a release build: a build from source has no program to replace.
    pub fn supported(&self) -> bool {
        self.0.installer.app_folder().is_some()
    }

    /// Whether `release` can be installed from inside the app (a release build, and a signed build of it).
    pub fn offers(&self, release: Option<&Release>) -> bool {
        release.is_some_and(Release::installable) && self.supported()
    }

    /// `listener` is called (from the download thread) whenever the state changes.
    pub fn subscribe(&self, listener: impl Fn() + Send + Sync + 'static) {
        locked(&self.0.listeners).push(Arc::new(listener));
    }

    /// Checks the app folder can be written (by an administrator, if not by this user), then downloads and checks `release` (on the calling thread;
    /// [`install`](Self::install) runs it on one of its own).
    pub fn prepare(&self, release: &Release) -> InstallState {
        let version = release.version.to_string();
        self.set(InstallState::new(InstallPhase::CheckingFolder, &version));
        let app = self.0.installer.app_folder();
        let access = app
            .as_ref()
            .map_or(FolderAccess::Refused, |app| self.0.installer.access(app));
        if access == FolderAccess::Refused {
            let shown = app
                .as_ref()
                .map_or_else(|| "None".to_owned(), |app| app.display().to_string());
            let error =
                UpdateError::new(UpdateProblem::NotWritable, format!("can't write {shown}"));
            return self.fail(&version, &error, app);
        }
        if access == FolderAccess::NeedsAdmin {
            tracing::info!(target: TARGET, "the app folder needs administrator rights: Windows asks for them at the restart");
        }
        self.set(InstallState::new(InstallPhase::Downloading, &version));
        let target = self.0.dir.join(&version);
        let mut progress = self.progress();
        let stop = self.download_stop();
        let watch = Watch {
            progress: &mut progress,
            stop: &stop,
        };
        match self.0.downloader.download(release, &target, watch) {
            // Cancelled after the last chunk: the program is kept for nothing, so it goes. A stop at shutdown alone
            // keeps a finished, checked build: the next start offers it as Restart to update.
            Ok(program) if self.0.cancelled.load(Ordering::SeqCst) => {
                self.dropped(&version, Some(&program))
            }
            Ok(program) => {
                let mut ready = InstallState::new(InstallPhase::Ready, &version);
                ready.path = Some(program);
                self.set(ready)
            }
            Err(error) if error.problem == UpdateProblem::Cancelled => self.dropped(&version, None),
            Err(error) => self.fail(&version, &error, None),
        }
    }

    /// Puts the prepared version in place and starts it, then quits the app the clean way (the new version
    /// waits for it); `false` when nothing is ready or it couldn't be put in place (the state says why).
    pub fn restart(&self, quit_app: &mut dyn FnMut() -> bool) -> bool {
        let state = self.state();
        let app = self.0.installer.app_folder();
        let (InstallPhase::Ready, Some(prepared), Some(app)) = (state.phase, &state.path, &app)
        else {
            tracing::warn!(target: TARGET, "restart to update asked with nothing ready ({})", state.phase.name());
            return false;
        };
        // Proven again just before it replaces the app: the file may have changed since it was checked.
        if let Err(error) = self.proves(&state.version, prepared) {
            self.fail(&state.version, &error, None);
            return false;
        }
        if let Err(error) = self
            .0
            .installer
            .start(prepared, app, &self.0.current_version)
        {
            self.fail(&state.version, &error, None);
            return false;
        }
        tracing::info!(target: TARGET, "restarting to update to {}", state.version);
        if !quit_app() {
            tracing::error!(target: TARGET, "the app could not be quit for the update: the new version waits for it to end");
        }
        true
    }

    /// Whether `name` is a version newer than the running one (any version, when that is unknown).
    fn is_newer(&self, name: &str) -> bool {
        version_or_none(name).is_some_and(|version| {
            self.0
                .current
                .as_ref()
                .is_none_or(|current| version > *current)
        })
    }

    /// The build a prepared version's folder holds for this copy (a build of the other kind is never offered).
    fn prepared_program(&self, folder: &Path) -> PathBuf {
        folder.join(self.0.installer.build().kept())
    }
}
