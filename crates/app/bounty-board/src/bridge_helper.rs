/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.754023
+ Revised: 	2026/12/21 20:11:39.415443
*/

//! The bridge zip's `pythonw.exe` (`src/bin/pythonw.rs`): what a 0.x copy starts to finish its update to this app.
//!
//! A 0.x copy unpacks `bounty-board-<version>-windows.zip` and starts the `pythonw.exe` in it with `-m bounty_board
//! --finish-update --source … --target … --wait-pid … --from-version …` (`platform/windows`' `update::helper`), as it
//! started its own Python's. This program reads those arguments ([`FinishArgs::parse`]) and does what the 0.x helper
//! did (`update::finish`, the Python app's `--finish-update` in `__main__.py`): it opens the usual log, then sets the
//! crash hooks (a panic on any thread is logged with its place and backtrace, [`crate::crash_hooks`]), takes no
//! instance lock (the app it replaces is quitting), swaps the app folder and starts the new version. A failure puts
//! the old version back and records why for its next start; even a crash is logged and answered with exit code 1.
//!
//! A 0.x copy starts it detached, with no console and no standard streams, so what the log can't hold is said in the
//! start's error box ([`crate::failure`]): a data folder it can't use ends the run before the swap
//! ([`data_unusable`]), and a log it couldn't open is said once the work is done ([`Helper::run`]), since a box
//! waits for a click and the update must not wait for one.
//!
//! The 0.x start-at-logon entry also starts the app's `pythonw.exe` (`-c "…BOUNTY_BOARD_MINIMIZED…"`): until the app
//! rewrites that entry at its first start (`RegistryAutostart::carry_over`), this program starts the app beside it
//! hidden in the tray, so the first logon after the update still starts it.

use crate::{
    crash_hooks,
    failure::{self, ErrorBox, Failure, Reading},
    logging,
    paths::DataFolder,
    start::pc,
};
use bounty_board_update::install::RESULT_FILE;
use bounty_board_windows::{
    autostart::MINIMIZED_OPTION,
    packaged::{EXECUTABLE, MINIMIZED_ENV},
    process::Launch,
    update::{DETACHED, FinishArgs, FinishJob, UpdateWorld, clean_env, finish},
};
use std::{
    any::Any,
    fmt::Display,
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
};

const TARGET: &str = "bounty_board::main";

/// The exit code when the program was asked for nothing it does.
pub const NOT_ASKED: i32 = 2;

/// What the arguments after the program ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// A 0.x copy's update to finish.
    Finish(FinishArgs),
    /// The 0.x start-at-logon entry: the app, hidden in the tray.
    Logon,
    /// Anything else.
    Nothing,
}

impl Asked {
    pub fn of(args: &[&str]) -> Self {
        if let Some(finish) = FinishArgs::parse(args) {
            return Self::Finish(finish);
        }
        match args {
            ["-c", code] if code.contains(MINIMIZED_ENV) => Self::Logon,
            _ => Self::Nothing,
        }
    }
}

/// What the program sets up in its process before any work, in this order, and how it tells the person what the log
/// can't hold ([`Helper::run`]).
pub trait Process {
    /// Open the app's log in `logs`; `Err` says why there is none. The work still goes on without one, since the
    /// update matters more than its log.
    fn open_log(&mut self, logs: &Path) -> Result<(), String>;
    /// Log every panic from here on, on any thread, with its place and backtrace ([`crate::crash_hooks`]).
    fn install_crash_hooks(&mut self);
    /// Say `failure` where the person sees it: the error output, and a box when nothing reads that.
    fn tell(&mut self, failure: &Failure);
}

/// The real process: the app's log and crash hooks, and the start's error box when nothing reads the error output (a
/// 0.x copy gives it none).
pub struct RealProcess {
    pub reading: Reading,
    pub error_box: Box<dyn ErrorBox>,
}

impl RealProcess {
    /// The process as Windows started it: its error output read or not, Windows' own box.
    pub fn of_this_run() -> Self {
        Self {
            reading: failure::error_output_is_read(),
            error_box: Box::new(failure::WindowsBox),
        }
    }
}

impl Process for RealProcess {
    /// Also speaks the system's language from here on (the helper has no settings), once the log can say what Windows
    /// left unknown.
    fn open_log(&mut self, logs: &Path) -> Result<(), String> {
        let opened = logging::init(logs);
        pc::speak_the_systems(&pc::system_tag());
        opened.map(drop).map_err(|error| error.to_string())
    }

    fn install_crash_hooks(&mut self) {
        crash_hooks::install();
    }

    fn tell(&mut self, failure: &Failure) {
        failure::report_to(
            &failure.reason,
            failure.told.as_deref(),
            self.reading,
            &*self.error_box,
        );
    }
}

/// A data folder the helper can't use, for the reason `error`: the person is told, and the update ends unfinished
/// with exit code 1, before anything was moved (the swap's result has nowhere to go).
pub fn data_unusable(error: &dyn Display, process: &mut dyn Process) -> i32 {
    process.tell(&Failure {
        reason: format!("Bounty Board's update helper can't use its data folder: {error}"),
        told: Some(bounty_board_i18n::t_with(
            "startup.update_no_data_folder",
            &[("reason", error)],
        )),
    });
    1
}

/// A log the helper couldn't open, for the reason `error`.
fn unlogged(error: &str) -> Failure {
    Failure {
        reason: format!("Bounty Board's update helper couldn't open its log: {error}"),
        told: Some(bounty_board_i18n::t_with(
            "startup.update_unlogged",
            &[("reason", &error)],
        )),
    }
}

/// The helper's world: the data folder, the files and processes it works on, and `program`, this program's own path
/// as Windows told it (the app is beside it).
pub struct Helper<'a> {
    pub data: &'a DataFolder,
    pub world: &'a dyn UpdateWorld,
    pub program: &'a io::Result<PathBuf>,
}

impl Helper<'_> {
    /// Opens the log, sets the crash hooks, then does what `args` ask; the exit code. A log that couldn't be opened is
    /// told once an update is finished, never before, so the swap waits for no click. Only an update is told: at logon
    /// the app this starts opens the same log folder and tells its own failure, and with nothing asked nothing was done.
    pub fn run(&self, args: &[&str], process: &mut dyn Process) -> i32 {
        let log = process.open_log(&self.data.logs());
        process.install_crash_hooks();
        let asked = Asked::of(args);
        let code = self.work(&asked, args);
        if let (Err(error), Asked::Finish(_)) = (log, &asked) {
            process.tell(&unlogged(&error));
        }
        code
    }

    /// What `asked` (read from `args`) wants, done; the exit code.
    fn work(&self, asked: &Asked, args: &[&str]) -> i32 {
        match asked {
            Asked::Finish(finish) => finish_update(finish, self.data, self.world),
            Asked::Logon => start_hidden(self.world, &self.beside()),
            Asked::Nothing => {
                tracing::warn!(target: TARGET, "this pythonw.exe only finishes an update from a 0.x copy; it was started with {args:?}");
                NOT_ASKED
            }
        }
    }

    /// Where the app is: this program's folder, or the working folder (which a 0.x copy sets to it) when Windows
    /// won't say; logged, so only once the log is open.
    fn beside(&self) -> PathBuf {
        match self.program {
            Ok(program) => program.parent().map(PathBuf::from).unwrap_or_default(),
            Err(error) => {
                tracing::warn!(target: TARGET, "this program's own path is unknown ({error}): using the working folder");
                PathBuf::from(".")
            }
        }
    }
}

/// The update helper: the swap, logged; a crash is logged (by the crash hooks with its place and backtrace, here with
/// its message) and is a failed update.
fn finish_update(asked: &FinishArgs, data: &DataFolder, world: &dyn UpdateWorld) -> i32 {
    tracing::info!(target: TARGET, "update helper started (pid {})", world.pid());
    let job = FinishJob {
        target: asked.target.clone(),
        new: asked.source.clone(),
        old_version: asked.from_version.clone(),
        pid: asked.wait_pid,
        result_file: data.updates().join(RESULT_FILE),
    };
    match catch_unwind(AssertUnwindSafe(|| finish(&job, world))) {
        Ok(code) => code,
        Err(panic) => {
            tracing::error!(target: TARGET, "update helper failed: {}", panic_text(panic.as_ref()));
            1
        }
    }
}

/// What a panic said.
fn panic_text(panic: &(dyn Any + Send)) -> String {
    if let Some(text) = panic.downcast_ref::<&str>() {
        return (*text).to_owned();
    }
    panic
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_else(|| "a panic with no message".to_owned())
}

/// Starts the app in `folder` hidden in the tray, as the 0.x entry did.
fn start_hidden(world: &dyn UpdateWorld, folder: &Path) -> i32 {
    let launch = Launch {
        cwd: Some(folder.to_path_buf()),
        env: Some(clean_env(Vec::new())),
        ..Launch::new(
            folder.join(EXECUTABLE),
            vec![MINIMIZED_OPTION.to_owned()],
            DETACHED,
        )
    };
    match world.spawn(&launch) {
        Ok(()) => {
            tracing::info!(target: TARGET, "the 0.x start-at-logon entry started {} {MINIMIZED_OPTION}", launch.program.display());
            0
        }
        Err(error) => {
            tracing::error!(target: TARGET, "the 0.x start-at-logon entry could not start {}: {error}", launch.program.display());
            1
        }
    }
}

#[cfg(test)]
mod tests;
