/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.160495
+ Revised: 	2026/12/16 00:37:09.550630
*/

//! What the app shares with its Windows installer (`adapters/windows/installed.py`, Inno Setup).
//!
//! The installer puts the app in `<chosen folder>\app` and its uninstaller beside that folder: the 0.x update
//! swapped the whole app folder, and the uninstaller must outlive the swap. Setup keeps the same `AppId` for
//! every version, so the 1.0 installer upgrades a 0.x install in place.
//!
//! [`RunningMark`] is a named mutex the running app holds: Setup and the uninstaller look for it and ask for the
//! app to be quit first. [`record_version`] keeps the version Windows lists under Installed apps true after an
//! update from inside the app, which the installer never sees; a copy unpacked elsewhere has no such entry and
//! is left alone.

use crate::registry::{RegKey, Registry, is_missing};
use bounty_board_core::text::casefold;
use std::path::Path;

const TARGET: &str = "bounty_board::installed";

/// The installer's `AppId`: the same for every version, so a new one installs over the old.
pub const APP_ID: &str = "{63188584-314C-4F03-89E1-750595EFA7AE}";
/// Where Inno Setup registers a per-user install (under `HKEY_CURRENT_USER`).
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{63188584-314C-4F03-89E1-750595EFA7AE}_is1";
pub const APP_SUBFOLDER: &str = "app";
pub const RUNNING_MUTEX: &str = "BountyBoard.Running";

/// Writes `version` as the installed one when `app_folder` is the installer's, under `key`; whether it was
/// written. A failure is logged, never raised: the update itself is done.
pub fn record_version(
    registry: &dyn Registry,
    key: &str,
    app_folder: &Path,
    version: &str,
) -> bool {
    let location = match registry.read(RegKey::user(key), "InstallLocation") {
        Ok(location) => location,
        Err(error) if is_missing(&error) => {
            tracing::debug!(target: TARGET, "not installed by the installer: no version to record");
            return false;
        }
        Err(error) => return refused(version, &error),
    };
    if !same_folder(&Path::new(&location).join(APP_SUBFOLDER), app_folder) {
        tracing::debug!(target: TARGET, "{} is not the installed copy ({location}): its version is left alone", app_folder.display());
        return false;
    }
    if let Err(error) = registry.write(RegKey::user(key), "DisplayVersion", version) {
        return refused(version, &error);
    }
    tracing::info!(target: TARGET, "recorded {version} as the installed version");
    true
}

fn refused(version: &str, error: &std::io::Error) -> bool {
    tracing::warn!(target: TARGET, "could not record version {version} as the installed one: {error}");
    false
}

/// Whether `a` and `b` name the same folder, whatever the case (Python's `casefold`: `ß` is `ss`), the slashes and a slash at the end.
fn same_folder(a: &Path, b: &Path) -> bool {
    let plain = |path: &Path| {
        casefold(
            path.to_string_lossy()
                .replace('/', "\\")
                .trim_end_matches('\\'),
        )
    };
    plain(a) == plain(b)
}

/// The named mutex that tells the installer the app is running, from [`hold`](Self::hold) to
/// [`release`](Self::release) (or drop).
#[cfg(windows)]
pub struct RunningMark {
    name: String,
    handle: Option<windows_sys::Win32::Foundation::HANDLE>,
}

#[cfg(windows)]
impl RunningMark {
    /// The mark the installer looks for.
    pub fn new() -> Self {
        Self::named(RUNNING_MUTEX)
    }

    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            handle: None,
        }
    }

    /// Whether the mutex is held now. Without it the app still runs; only the installer can't tell.
    pub fn hold(&mut self) -> bool {
        if self.handle.is_none() {
            let name = crate::registry::wide(&self.name);
            // SAFETY: the name is NUL-ended; no security attributes, not owned.
            let handle = unsafe {
                windows_sys::Win32::System::Threading::CreateMutexW(
                    std::ptr::null(),
                    0,
                    name.as_ptr(),
                )
            };
            if handle.is_null() {
                let error = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                tracing::warn!(target: TARGET, "could not create the mutex {} (error {error}): the installer won't know the app is running", self.name);
                return false;
            }
            self.handle = Some(handle);
        }
        true
    }

    pub fn release(&mut self) {
        if let Some(handle) = self.handle.take() {
            // SAFETY: the handle came from CreateMutexW and is closed once.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(handle) };
        }
    }
}

#[cfg(windows)]
impl Default for RunningMark {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
impl Drop for RunningMark {
    fn drop(&mut self) {
        self.release();
    }
}

// SAFETY: a mutex handle may be used and closed from any thread.
#[cfg(windows)]
unsafe impl Send for RunningMark {}
