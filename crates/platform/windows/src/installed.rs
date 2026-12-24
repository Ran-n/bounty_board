/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.160495
+ Revised: 	2026/12/24 19:21:26.284207
*/

//! What the app shares with its Windows installer (`adapters/windows/installed.py`, Inno Setup).
//!
//! The installer puts the app in `<chosen folder>\app` and its uninstaller beside that folder: the 0.x update
//! swapped the whole app folder, and the uninstaller must outlive the swap. Setup keeps the same `AppId` for
//! every version, so the 1.0 installer upgrades a 0.x install in place.
//!
//! [`RunningMark`] is a named mutex the running app holds: Setup and the uninstaller look for it and ask for the
//! app to be quit first. [`record_version`] keeps the version Windows lists under Installed apps true after an
//! update that swaps the program itself (a 0.x or 1.0.0 copy's), which the installer never sees, and [`refresh_record`] brings it up to date at
//! start when it names another version; a copy unpacked elsewhere has no such entry and is left alone. The record of a
//! copy for all users is an administrator's: only its setup writes it, at every update, and the app only reads it.

use crate::registry::{Hive, RegKey, Registry, is_missing};
use bounty_board_core::text::casefold;
use bounty_board_update::version_or_none;
use std::path::{Path, PathBuf};

const TARGET: &str = "bounty_board::installed";

/// The installer's `AppId`: the same for every version, so a new one installs over the old.
pub const APP_ID: &str = "{63188584-314C-4F03-89E1-750595EFA7AE}";
/// Where Inno Setup registers an install: under `HKEY_LOCAL_MACHINE` for all users, `HKEY_CURRENT_USER` for one.
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{63188584-314C-4F03-89E1-750595EFA7AE}_is1";
pub const APP_SUBFOLDER: &str = "app";
/// The value in the installer's entry that only its setup writes: the version it installed (`bounty-board.iss`). An
/// update that swaps the program alone brings `DisplayVersion` up to date, never this one.
pub const SETUP_VERSION: &str = "BountyBoardSetup";
pub const RUNNING_MUTEX: &str = "BountyBoard.Running";

/// Writes `version` as the installed one when `app_folder` is the installer's, under `key`; whether it was
/// written. A failure is logged, never raised: the update itself is done.
pub fn record_version(
    registry: &dyn Registry,
    key: &str,
    app_folder: &Path,
    version: &str,
) -> bool {
    is_installed_copy(registry, key, app_folder, version) && write_version(registry, key, version)
}

/// At start: brings the installed-app record to the running `version` when `app_folder` is the installer's and
/// the record names another one (an update whose record write failed, or a record written for a version that
/// never started); whether it was written. A portable copy elsewhere never touches it.
pub fn refresh_record(
    registry: &dyn Registry,
    key: &str,
    app_folder: &Path,
    version: &str,
) -> bool {
    if !is_installed_copy(registry, key, app_folder, version) {
        return false;
    }
    let shown = match registry.read(RegKey::user(key), "DisplayVersion") {
        Ok(shown) if shown == version => {
            tracing::debug!(target: TARGET, "the installed-app record already names {version}");
            return false;
        }
        Ok(shown) => shown,
        Err(error) if is_missing(&error) => String::new(),
        Err(error) => return refused(version, &error),
    };
    tracing::info!(target: TARGET, "the installed-app record names {shown:?}, this copy is {version}: bringing it up to date");
    write_version(registry, key, version)
}

/// Whether `app_folder` is the copy the installer put in its `InstallLocation` for this user, whose record the app may
/// write (an unreadable record is logged).
fn is_installed_copy(registry: &dyn Registry, key: &str, app_folder: &Path, version: &str) -> bool {
    let found = found(registry, key, app_folder).is_some_and(|install| !install.all_users);
    if !found {
        tracing::debug!(target: TARGET, "{} is not this user's installed copy: its version {version} is left alone", app_folder.display());
    }
    found
}

/// The installer's copy: its folder (the record's `InstallLocation`, the uninstaller's folder), and whether it is for
/// all users (`C:\Program Files`, administrator rights to change it) or only for this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub location: PathBuf,
    pub all_users: bool,
}

/// The install `app_folder` is the `app` folder of; `None` for a copy elsewhere, or when no record can be read (logged).
pub fn found(registry: &dyn Registry, key: &str, app_folder: &Path) -> Option<Install> {
    [Hive::CurrentUser, Hive::LocalMachine]
        .into_iter()
        .find_map(|hive| {
            Some(Install {
                location: location_in(registry, RegKey::new(hive, key), app_folder)?,
                all_users: hive == Hive::LocalMachine,
            })
        })
}

fn location_in(registry: &dyn Registry, entry: RegKey<'_>, app_folder: &Path) -> Option<PathBuf> {
    let who = entry.hive.label();
    let location = match registry.read(entry, "InstallLocation") {
        Ok(location) => location,
        Err(error) if is_missing(&error) => {
            tracing::debug!(target: TARGET, "no record of an install in {who}");
            return None;
        }
        Err(error) => {
            tracing::warn!(target: TARGET, "the installed-app record in {who} can't be read: {error}");
            return None;
        }
    };
    let location = PathBuf::from(location);
    if !same_folder(&location.join(APP_SUBFOLDER), app_folder) {
        tracing::debug!(target: TARGET, "{} is not the installed copy ({})", app_folder.display(), location.display());
        return None;
    }
    Some(location)
}

/// Whether the installer's copy in `app_folder` runs `version` without that version's setup having run: an older
/// updater swapped the program alone. A record that can't be read says nothing (logged).
pub fn swapped(registry: &dyn Registry, key: &str, app_folder: &Path, version: &str) -> bool {
    if !is_installed_copy(registry, key, app_folder, version) {
        return false;
    }
    match registry.read(RegKey::user(key), SETUP_VERSION) {
        Ok(installed) => installed != version,
        Err(error) if is_missing(&error) => true,
        Err(error) => {
            tracing::warn!(target: TARGET, "which version's setup ran last can't be read: {error}");
            false
        }
    }
}

/// Writes `version` in the record as the installer does: its major and minor numbers (`VersionMajor` and
/// `MajorVersion`, `VersionMinor` and `MinorVersion`), then `DisplayVersion` last, so a write that fails part-way
/// leaves the record behind and the next start tries again.
fn write_version(registry: &dyn Registry, key: &str, version: &str) -> bool {
    let entry = RegKey::user(key);
    if let Some(parsed) = version_or_none(version) {
        let fields = [
            (["VersionMajor", "MajorVersion"], &parsed.major),
            (["VersionMinor", "MinorVersion"], &parsed.minor),
        ];
        for (names, part) in fields {
            let Ok(number) = part.to_string().parse::<u32>() else {
                tracing::warn!(target: TARGET, "version {version} has a number too large for the record: {names:?} left as they are");
                continue;
            };
            for name in names {
                if let Err(error) = registry.write_number(entry, name, number) {
                    return refused(version, &error);
                }
            }
        }
    }
    if let Err(error) = registry.write(entry, "DisplayVersion", version) {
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
