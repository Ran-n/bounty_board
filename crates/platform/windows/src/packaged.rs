/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.363072
+ Revised: 	2026/12/16 00:48:14.394766
*/

//! How this copy was built and started (`adapters/windows/packaged.py`, `adapters/app_version.py`).
//!
//! A release build ([`names::release_target`] is set) is `bounty-board.exe` in its app folder: what an update
//! replaces and start at logon starts. A build from source has no such program. The version is compiled in, so
//! it is never unknown.
//!
//! Two flags reach a start through its environment, each read once and taken out so a second window (or the
//! next start) doesn't inherit it: [`MINIMIZED_ENV`], which the 0.x start-at-logon launcher sets, and
//! [`UPDATED_ENV`], the version an update just replaced (set by this app's update and by the 0.x helper alike).
//! [`WAIT_PID_ENV`] names the process an update replaced, for the new version to wait for it to end.

#[cfg(windows)]
mod version_info;

#[cfg(windows)]
pub use version_info::{
    FileVersion, SystemVersionApi, VersionApi, file_version, file_version_with,
};

use bounty_board_core::text::strip;
use bounty_board_update::names;
use std::path::{Path, PathBuf};

pub const EXECUTABLE: &str = names::EXECUTABLE;
/// What a 0.x copy starts its update helper as, beside the new version's `bounty-board.exe`.
pub const PYTHON_LAUNCHER: &str = "pythonw.exe";
/// Set to `1` by the 0.x start-at-logon launcher, since its executable took no `--minimized`.
pub const MINIMIZED_ENV: &str = "BOUNTY_BOARD_MINIMIZED";
/// The version an update just replaced, for the new version's first start.
pub const UPDATED_ENV: &str = "BOUNTY_BOARD_UPDATED_FROM";
/// The process an update replaced: the new version waits for it to end before it starts its work.
pub const WAIT_PID_ENV: &str = "BOUNTY_BOARD_WAIT_PID";

/// The facts of this copy: whether it is a release build, and its program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packaged {
    target: Option<&'static str>,
    program: Option<PathBuf>,
}

impl Packaged {
    /// This running copy.
    pub fn detect() -> Self {
        let program = std::env::current_exe()
            .inspect_err(|error| tracing::warn!(target: "bounty_board::packaged", "could not find this program's file: {error}"))
            .ok();
        Self::new(names::release_target(), program)
    }

    /// A copy built for `target` (none: from source) running `program`.
    pub fn new(target: Option<&'static str>, program: Option<PathBuf>) -> Self {
        Self { target, program }
    }

    /// The release build's `bounty-board.exe`, or `None` when run from source (or the file isn't there).
    pub fn host_executable(&self) -> Option<PathBuf> {
        self.target?;
        self.program.clone().filter(|program| program.is_file())
    }

    /// The folder of the release build, which an update replaces the program in.
    pub fn app_folder(&self) -> Option<PathBuf> {
        self.host_executable()?.parent().map(Path::to_path_buf)
    }

    /// The program that runs this copy: the release build's, or the one built from source.
    pub fn program(&self) -> Option<&Path> {
        self.program.as_deref()
    }
}

/// What a 0.x copy starts beside the new version's `host` to finish its update.
pub fn python_launcher(host: &Path) -> PathBuf {
    host.with_file_name(PYTHON_LAUNCHER)
}

/// The running version, as every User-Agent, the run header, the licence server and the update check read it.
pub fn app_version() -> &'static str {
    names::current_version()
}

/// The environment variable `name`, taken out of this process's environment.
fn take_env(name: &str) -> Option<String> {
    let value = std::env::var(name).ok();
    if value.is_some() {
        // SAFETY: read at start, before the app starts its threads; nothing else reads these variables.
        unsafe { std::env::remove_var(name) };
    }
    value
}

/// Whether the 0.x start-at-logon launcher asked for the tray.
pub fn started_minimized() -> bool {
    take_env(MINIMIZED_ENV).as_deref() == Some("1")
}

/// The version this start replaced, when an update just started it.
pub fn updated_from() -> Option<String> {
    take_env(UPDATED_ENV).filter(|version| !version.is_empty())
}

/// The process this start must wait for: the version an update replaced.
pub fn waits_for() -> Option<u32> {
    let value = take_env(WAIT_PID_ENV)?;
    strip(&value)
        .parse()
        .inspect_err(|_| tracing::warn!(target: "bounty_board::packaged", "{WAIT_PID_ENV} is not a process id: {value:?}"))
        .ok()
}
