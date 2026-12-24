/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.576520
+ Revised: 	2026/12/24 19:21:27.389791
*/

//! Installing an update on Windows (`adapters/windows/update_install.py`).
//!
//! This app is one program: `bounty-board.exe` installed, or the portable file under whatever name it was saved. An
//! installed copy updates by running the new version's setup as it closes ([`setup`]); the rest is the portable copy's.
//! [`WindowsUpdateInstaller::start`] moves the running program aside to `<its name>.previous` (Windows lets a
//! running program be renamed, not overwritten), copies the new version in under the same name, starts it with the
//! version it replaced ([`UPDATED_ENV`]) and this process's id ([`WAIT_PID_ENV`]), which it waits for, and only
//! then tells Windows' list of installed apps the new version when the installer put the app there. Any failure
//! puts the old program back where it was: the app keeps running and says why. In a folder only an administrator can
//! write, the swap is done by this program run again with those rights ([`elevated`]). The next start deletes what was
//! moved aside and brings the installed-app record up to date if it names another version.
//!
//! Not the `self-replace` crate the plan first named (`docs/design-decisions.md`, "Updates"): it replaces only the running
//! program and gives no way to put the old one back. The swap here takes any target folder (the one the
//! installer was handed, as the 0.x bridge's does), and the tests hold it to the Python app's promise: a copy or
//! a start that fails leaves the old program in place, byte for byte.
//!
//! A 0.x copy updates differently: it unpacks the bridge zip and starts the new version's `pythonw.exe -m
//! bounty_board --finish-update …` ([`helper::helper_argv`]), a helper that waits for the old app to quit, moves its
//! whole folder aside to `<folder>.previous`, copies the new one in and starts it; every failure puts the old
//! folder back, writes `updates/result.json` (read by the next start) and starts the old version. [`finish`] is
//! that helper's work, so the bridge zip's program can do it.
//!
//! Everything that touches files, processes or the registry goes through an [`UpdateWorld`], so the tests can
//! fail each step on real folders.

pub mod all_users;
pub mod elevated;
pub mod finish;
pub mod helper;
pub mod installer;
#[cfg(windows)]
pub(crate) mod rights;
pub mod setup;
pub mod wait;
mod world;

pub use finish::{FinishJob, finish};
pub use helper::{FinishArgs, clean_env, helper_argv, helper_env, helper_launch};
pub use installer::WindowsUpdateInstaller;
#[cfg(windows)]
pub use wait::SystemKernel;
pub use wait::{Kernel, wait_for_exit};
pub use world::{SystemWorld, UpdateWorld};

use crate::{
    packaged::{UPDATED_ENV, WAIT_PID_ENV},
    process::{CREATE_NO_WINDOW, DETACHED_PROCESS},
};
use bounty_board_update::FolderAccess;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const TARGET: &str = "bounty_board::update";

/// The flag that makes a 0.x copy's started program the update helper.
pub const FINISH_FLAG: &str = "--finish-update";
/// The new version starts on its own, with no console window.
pub const DETACHED: u32 = CREATE_NO_WINDOW | DETACHED_PROCESS;
/// How long the helper waits for the app to quit.
pub const WAIT: Duration = Duration::from_secs(60);
/// Windows lets go of a quit process's files a moment after it is gone, and a page or sign-in window left by an
/// app that crashed ends by itself within about 15 s: moving the old version aside is tried again for up to 30
/// seconds before giving up.
pub const MOVE_TRIES: u32 = 60;
pub const MOVE_PAUSE: Duration = Duration::from_millis(500);
/// What the old version is moved aside as: `<folder>.previous`, `bounty-board.exe.previous`.
pub const PREVIOUS: &str = ".previous";
/// The file written and removed to see whether a folder can be written.
pub const PROBE: &str = ".update-test";

/// Where `target` (a folder or a program) is moved aside to.
pub fn previous_of(target: &Path) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(PREVIOUS);
    target.with_file_name(name)
}

/// Whether a file can be created (and removed) in `folder`. Only Windows' own "access denied" says an administrator
/// could: nothing else ever leads to its prompt.
pub fn access(folder: &Path) -> FolderAccess {
    const ACCESS_DENIED: i32 = 5;
    let probe = folder.join(PROBE);
    match std::fs::write(&probe, b"").and_then(|()| std::fs::remove_file(&probe)) {
        Ok(()) => FolderAccess::Writable,
        Err(error) if error.raw_os_error() == Some(ACCESS_DENIED) => {
            tracing::info!(target: TARGET, "the app folder {} needs administrator rights", folder.display());
            FolderAccess::NeedsAdmin
        }
        Err(error) => {
            tracing::warn!(target: TARGET, "the app folder {} can't be written: {error}", folder.display());
            FolderAccess::Refused
        }
    }
}

/// Whether `error` is Windows saying a file is in use (a window, a virus scanner), which passes.
pub fn in_use(error: &std::io::Error) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    const LOCK_VIOLATION: i32 = 33;
    error.kind() == std::io::ErrorKind::PermissionDenied
        || matches!(
            error.raw_os_error(),
            Some(SHARING_VIOLATION | LOCK_VIOLATION)
        )
}

/// The environment the new version starts with: this one cleaned ([`clean_env`]), with the version it replaced and,
/// when it must wait for one, the process to wait for.
pub fn new_version_env(old_version: &str, wait_for: Option<u32>) -> Vec<(String, String)> {
    let mut extra = vec![(UPDATED_ENV.to_owned(), old_version.to_owned())];
    extra.extend(wait_for.map(|pid| (WAIT_PID_ENV.to_owned(), pid.to_string())));
    clean_env(extra)
}
