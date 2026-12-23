/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.124159
+ Revised: 	2026/12/23 17:35:11.220444
*/

//! Fakes of the install's ports: the downloader and the installer.

use super::locked;
use crate::{
    names::Build,
    ports::{
        FolderAccess, Reopen, UpdateDownloader, UpdateError, UpdateInstaller, UpdateProblem, Watch,
    },
    release::Release,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, PoisonError},
    time::Duration,
};

/// A gate a fake waits at until it is opened (Python's `threading.Event` in the role of `hold`).
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    pub fn open(&self) {
        *locked(&self.0.0) = true;
        self.0.1.notify_all();
    }

    /// Waits until it is opened, or `limit` passes; whether it was opened (Python's `Event.wait`).
    pub fn wait(&self, limit: Duration) -> bool {
        let open = locked(&self.0.0);
        let (open, _) = self
            .0
            .1
            .wait_timeout_while(open, limit, |open| !*open)
            .unwrap_or_else(PoisonError::into_inner);
        *open
    }
}

/// What the fake download does instead of finishing.
#[derive(Debug, Clone)]
pub enum Outcome {
    Finish,
    Fail(UpdateError),
    /// A bug: the download panics with this message.
    Panic(String),
}

/// "Downloads" a release into `<target>/bounty-board.exe`, reporting `steps` of progress out of `total`; or
/// fails as `outcome` says. With a `hold` it waits at the gate after each step.
pub struct FakeUpdateDownloader {
    pub total: Mutex<Option<u64>>,
    pub steps: Mutex<Vec<u64>>,
    pub outcome: Mutex<Outcome>,
    pub hold: Mutex<Option<Gate>>,
    pub calls: Mutex<Vec<(String, PathBuf)>>,
}

impl Default for FakeUpdateDownloader {
    fn default() -> Self {
        Self {
            total: Mutex::new(Some(1000)),
            steps: Mutex::new(vec![0, 250, 500, 1000]),
            outcome: Mutex::new(Outcome::Finish),
            hold: Mutex::new(None),
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl FakeUpdateDownloader {
    pub fn set_outcome(&self, outcome: Outcome) {
        *locked(&self.outcome) = outcome;
    }

    pub fn calls(&self) -> Vec<(String, PathBuf)> {
        locked(&self.calls).clone()
    }
}

impl UpdateDownloader for FakeUpdateDownloader {
    fn download(
        &self,
        release: &Release,
        target_dir: &Path,
        watch: Watch<'_>,
    ) -> Result<PathBuf, UpdateError> {
        locked(&self.calls).push((release.version.to_string(), target_dir.to_path_buf()));
        let (total, steps, hold) = (
            *locked(&self.total),
            locked(&self.steps).clone(),
            locked(&self.hold).clone(),
        );
        for done in steps {
            (watch.progress)(done, total);
            if let Some(gate) = &hold {
                // Longer than any wait for a stop, so a test that stops while it is held sees it still running.
                gate.wait(Duration::from_secs(60));
            }
            // As the real download does between chunks, with nothing kept.
            if watch.stop.is_set() {
                let detail = format!("stopped at {done} bytes");
                return Err(UpdateError::new(UpdateProblem::Cancelled, detail));
            }
        }
        match locked(&self.outcome).clone() {
            Outcome::Fail(error) => return Err(error),
            Outcome::Panic(message) => panic!("{message}"),
            Outcome::Finish => {}
        }
        let program = target_dir.join(release.build.kept());
        std::fs::create_dir_all(target_dir)
            .and_then(|()| fake_prepared(&program, b"MZ new"))
            .map_err(|error| fake_disk(&error))?;
        Ok(program)
    }

    /// The program proves when the `.b3` kept beside it names its BLAKE3 hash, as [`fake_prepared`] writes it.
    fn recheck(&self, version: &str, program: &Path) -> Result<(), UpdateError> {
        let damaged = |detail: String| UpdateError::new(UpdateProblem::Damaged, detail);
        let kept = std::fs::read_to_string(kept_checksum(program)).map_err(|error| {
            UpdateError::new(UpdateProblem::Unsigned, format!("{version}: {error}"))
        })?;
        let bytes = std::fs::read(program).map_err(|error| damaged(error.to_string()))?;
        if kept.trim() != blake3::hash(&bytes).to_hex().as_str() {
            return Err(damaged(format!("{version}: checksum mismatch")));
        }
        Ok(())
    }
}

/// Where the fake keeps a prepared program's checksum.
fn kept_checksum(program: &Path) -> PathBuf {
    let mut name = program.file_name().unwrap_or_default().to_os_string();
    name.push(".b3");
    program.with_file_name(name)
}

/// Writes `content` as the prepared `program` with its checksum beside it, as a download that proved it leaves it.
pub fn fake_prepared(program: &Path, content: &[u8]) -> std::io::Result<()> {
    std::fs::write(program, content)?;
    std::fs::write(
        kept_checksum(program),
        blake3::hash(content).to_hex().as_str(),
    )
}

fn fake_disk(error: &std::io::Error) -> UpdateError {
    UpdateError::new(UpdateProblem::Disk, error.to_string())
}

/// The release build's folder (`None` = a build from source); records each start, or fails it.
pub struct FakeUpdateInstaller {
    pub app: Mutex<Option<PathBuf>>,
    pub access: Mutex<FolderAccess>,
    pub started: Mutex<Vec<(PathBuf, PathBuf, String)>>,
    pub error: Mutex<Option<UpdateError>>,
    pub left: Mutex<Option<PathBuf>>,
    pub order: Arc<Mutex<Vec<&'static str>>>,
    /// The versions [`UpdateInstaller::settle`] was told, in order.
    pub settled: Mutex<Vec<String>>,
    /// Whether an older updater swapped this copy, and the setups run to catch it up.
    pub swapped: Mutex<bool>,
    pub caught_up: Mutex<Vec<(PathBuf, String, Reopen)>>,
    /// The build this copy takes: the portable one unless a test makes it an installed copy.
    pub build: Mutex<Build>,
}

impl FakeUpdateInstaller {
    pub fn new(app: Option<PathBuf>) -> Self {
        Self {
            app: Mutex::new(app),
            access: Mutex::new(FolderAccess::Writable),
            started: Mutex::new(Vec::new()),
            error: Mutex::new(None),
            left: Mutex::new(None),
            order: Arc::new(Mutex::new(Vec::new())),
            settled: Mutex::new(Vec::new()),
            swapped: Mutex::new(false),
            caught_up: Mutex::new(Vec::new()),
            build: Mutex::new(Build::Portable),
        }
    }

    pub fn started(&self) -> Vec<(PathBuf, PathBuf, String)> {
        locked(&self.started).clone()
    }

    pub fn order(&self) -> Vec<&'static str> {
        locked(&self.order).clone()
    }
}

impl UpdateInstaller for FakeUpdateInstaller {
    fn app_folder(&self) -> Option<PathBuf> {
        locked(&self.app).clone()
    }

    fn build(&self) -> Build {
        *locked(&self.build)
    }

    fn access(&self, _folder: &Path) -> FolderAccess {
        *locked(&self.access)
    }

    fn leftovers(&self) -> Vec<PathBuf> {
        locked(&self.left)
            .iter()
            .filter(|left| left.exists())
            .cloned()
            .collect()
    }

    fn settle(&self, version: &str) {
        locked(&self.settled).push(version.to_owned());
    }

    fn swapped(&self, _version: &str) -> bool {
        *locked(&self.swapped)
    }

    fn catch_up(&self, setup: &Path, version: &str, reopen: Reopen) -> Result<(), UpdateError> {
        if let Some(error) = locked(&self.error).clone() {
            return Err(error);
        }
        let run = (setup.to_path_buf(), version.to_owned(), reopen);
        locked(&self.caught_up).push(run);
        Ok(())
    }

    fn start(&self, prepared: &Path, target: &Path, old_version: &str) -> Result<(), UpdateError> {
        locked(&self.order).push("helper");
        if let Some(error) = locked(&self.error).clone() {
            return Err(error);
        }
        let start = (
            prepared.to_path_buf(),
            target.to_path_buf(),
            old_version.to_owned(),
        );
        locked(&self.started).push(start);
        Ok(())
    }
}
