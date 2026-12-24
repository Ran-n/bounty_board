/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.120041
+ Revised: 	2026/12/24 19:21:26.540054
*/

//! What the app shares with its installer (`tests/adapters/windows/test_installed.py`): the mutex Setup looks for
//! while the app runs, and the installed version kept true in the registry after an update from inside the app,
//! only for the installer's own copy.

use super::fakes::MemoryRegistry;
use crate::{
    installed::{
        RUNNING_MUTEX, RunningMark, SETUP_VERSION, UNINSTALL_KEY, record_version, refresh_record,
        swapped,
    },
    registry::{Hive, RegKey, Registry},
};
use bounty_board_core::log_capture::logs_at;
use std::{io, path::Path, sync::Arc};
use tracing::Level;

fn entry() -> RegKey<'static> {
    RegKey::user(UNINSTALL_KEY)
}

fn installed_in(folder: &str) -> Arc<MemoryRegistry> {
    let registry = MemoryRegistry::new();
    registry
        .set(entry(), "InstallLocation", folder)
        .set(entry(), "DisplayVersion", "0.17.0");
    registry
}

fn shown(registry: &MemoryRegistry) -> Option<String> {
    registry.value(entry(), "DisplayVersion")
}

#[test]
fn test_the_uninstall_key_is_inno_setups_per_user_entry_for_the_app_id() {
    assert_eq!(
        UNINSTALL_KEY,
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{63188584-314C-4F03-89E1-750595EFA7AE}_is1"
    );
}

#[test]
fn test_an_update_of_the_installed_copy_records_its_version() {
    let registry = installed_in(r"C:\Users\ana\AppData\Local\Programs\Bounty Board\");
    let app = Path::new(r"C:\Users\ana\AppData\Local\Programs\Bounty Board\app");
    assert!(record_version(
        registry.as_ref(),
        UNINSTALL_KEY,
        app,
        "0.18.0"
    ));
    assert_eq!(shown(&registry).as_deref(), Some("0.18.0"));
    // Read once, then the four numbers and the shown version written, as the installer writes them.
    let touched = registry.touched.lock().unwrap().clone();
    assert_eq!(
        touched,
        vec![(Hive::CurrentUser, UNINSTALL_KEY.to_owned()); 6],
        "{touched:?}"
    );
}

/// Only an administrator may write it, and only its setup ever changes that copy.
#[test]
fn test_the_record_of_a_copy_for_all_users_is_only_read() {
    let registry = MemoryRegistry::new();
    let shared = RegKey::new(Hive::LocalMachine, UNINSTALL_KEY);
    registry
        .set(shared, "InstallLocation", r"C:\Program Files\Bounty Board\")
        .set(shared, "DisplayVersion", "0.17.0");
    let app = Path::new(r"C:\Program Files\Bounty Board\app");
    assert!(!refresh_record(
        registry.as_ref(),
        UNINSTALL_KEY,
        app,
        "0.18.0"
    ));
    assert!(!record_version(
        registry.as_ref(),
        UNINSTALL_KEY,
        app,
        "0.18.0"
    ));
    assert!(!swapped(registry.as_ref(), UNINSTALL_KEY, app, "0.18.0"));
    let kept = registry.value(shared, "DisplayVersion");
    assert_eq!(kept.as_deref(), Some("0.17.0"));
}

#[test]
fn regression_the_major_and_minor_numbers_are_recorded_as_the_installer_writes_them() {
    let registry = installed_in(r"C:\Apps\Bounty Board\");
    let app = Path::new(r"C:\Apps\Bounty Board\app");
    assert!(record_version(
        registry.as_ref(),
        UNINSTALL_KEY,
        app,
        "1.12.3"
    ));
    for (name, number) in [
        ("VersionMajor", 1),
        ("MajorVersion", 1),
        ("VersionMinor", 12),
        ("MinorVersion", 12),
    ] {
        assert_eq!(registry.number(entry(), name), Some(number), "{name}");
    }
}

#[test]
fn regression_a_record_left_behind_is_brought_up_to_date_at_start() {
    let registry = installed_in(r"C:\Apps\Bounty Board\");
    let app = Path::new(r"C:\Apps\Bounty Board\app");
    assert!(refresh_record(
        registry.as_ref(),
        UNINSTALL_KEY,
        app,
        "0.18.0"
    ));
    assert_eq!(shown(&registry).as_deref(), Some("0.18.0"));
    assert_eq!(registry.number(entry(), "MinorVersion"), Some(18));
    let (again, logs) = logs_at(Level::INFO, || {
        refresh_record(registry.as_ref(), UNINSTALL_KEY, app, "0.18.0")
    });
    assert!(
        !again && logs.is_empty(),
        "already right: nothing written ({logs})"
    );
}

#[test]
fn test_a_record_naming_a_version_that_never_started_is_set_back_to_the_running_one() {
    let registry = installed_in(r"C:\Apps\Bounty Board\");
    registry.set(entry(), "DisplayVersion", "1.1.0");
    let app = Path::new(r"C:\Apps\Bounty Board\app");
    assert!(refresh_record(
        registry.as_ref(),
        UNINSTALL_KEY,
        app,
        "1.0.0"
    ));
    assert_eq!(shown(&registry).as_deref(), Some("1.0.0"));
}

#[test]
fn test_a_portable_copy_never_refreshes_the_record() {
    let registry = installed_in(r"C:\Apps\Bounty Board\");
    let portable = Path::new(r"D:\Tools");
    assert!(!refresh_record(
        registry.as_ref(),
        UNINSTALL_KEY,
        portable,
        "0.18.0"
    ));
    assert_eq!(shown(&registry).as_deref(), Some("0.17.0"));
    assert!(!refresh_record(
        MemoryRegistry::new().as_ref(),
        UNINSTALL_KEY,
        portable,
        "0.18.0"
    ));
}

#[test]
fn regression_a_number_that_wont_write_leaves_the_shown_version_behind_for_the_next_start() {
    let registry = installed_in(r"C:\Apps\Bounty Board\");
    *registry.refuse_writes.lock().unwrap() = true;
    let app = Path::new(r"C:\Apps\Bounty Board\app");
    let (written, logs) = logs_at(Level::WARN, || {
        refresh_record(registry.as_ref(), UNINSTALL_KEY, app, "0.18.0")
    });
    assert!(!written);
    assert!(logs.contains("could not record version 0.18.0"), "{logs}");
    assert_eq!(shown(&registry).as_deref(), Some("0.17.0"));
}

#[test]
fn test_the_install_folder_is_matched_whatever_its_case_and_trailing_slash() {
    for location in [
        r"c:\apps\BOUNTY board",
        r"C:\Apps\Bounty Board\",
        "C:/Apps/Bounty Board/",
    ] {
        let registry = installed_in(location);
        assert!(
            record_version(
                registry.as_ref(),
                UNINSTALL_KEY,
                Path::new(r"C:\Apps\Bounty Board\app"),
                "0.18.0"
            ),
            "{location}"
        );
        assert_eq!(shown(&registry).as_deref(), Some("0.18.0"));
    }
}

#[test]
fn regression_the_install_folder_is_matched_by_casefold_not_lowercase() {
    // Python compares `casefold()`: `ß` is `ss` and the ligature `ﬁ` is `fi`, which lowercasing alone tells apart.
    for (location, app) in [
        ("C:\\Apps\\Stra\u{df}e\\", r"C:\Apps\STRASSE\app"),
        ("C:\\Apps\\\u{fb01}les", r"C:\Apps\FILES\app"),
    ] {
        let registry = installed_in(location);
        assert!(
            record_version(registry.as_ref(), UNINSTALL_KEY, Path::new(app), "0.18.0"),
            "{location} against {app}"
        );
        assert_eq!(shown(&registry).as_deref(), Some("0.18.0"));
    }
}

#[test]
fn test_a_copy_unzipped_elsewhere_leaves_the_installed_version_alone() {
    let registry = installed_in(r"C:\Apps\Bounty Board\");
    assert!(!record_version(
        registry.as_ref(),
        UNINSTALL_KEY,
        Path::new(r"D:\Documents\bounty-board"),
        "0.18.0"
    ));
    let folder_itself = Path::new(r"C:\Apps\Bounty Board");
    assert!(
        !record_version(registry.as_ref(), UNINSTALL_KEY, folder_itself, "0.18.0"),
        "the folder itself is not the app"
    );
    assert_eq!(shown(&registry).as_deref(), Some("0.17.0"));
}

#[test]
fn test_without_an_install_nothing_is_recorded() {
    let registry = MemoryRegistry::new();
    let app = Path::new(r"C:\Apps\Bounty Board\app");
    let (recorded, logs) = logs_at(Level::DEBUG, || {
        record_version(registry.as_ref(), UNINSTALL_KEY, app, "0.18.0")
    });
    assert!(!recorded);
    assert!(logs.contains("no record of an install in HKCU"), "{logs}");
}

#[test]
fn test_an_entry_without_a_folder_is_treated_as_no_install() {
    let registry = MemoryRegistry::new();
    registry.set(entry(), "DisplayVersion", "0.17.0");
    assert!(!record_version(
        registry.as_ref(),
        UNINSTALL_KEY,
        Path::new(r"C:\Apps\Bounty Board\app"),
        "0.18.0"
    ));
    assert_eq!(shown(&registry).as_deref(), Some("0.17.0"));
}

#[test]
fn test_a_registry_that_refuses_the_write_is_logged_not_raised() {
    let registry = installed_in(r"C:\Apps\Bounty Board\");
    *registry.refuse_writes.lock().unwrap() = true;
    let app = Path::new(r"C:\Apps\Bounty Board\app");
    let (recorded, logs) = logs_at(Level::WARN, || {
        record_version(registry.as_ref(), UNINSTALL_KEY, app, "0.18.0")
    });
    assert!(!recorded);
    assert!(
        logs.contains("could not record version 0.18.0") && logs.contains("access denied"),
        "{logs}"
    );
}

#[test]
fn unit_an_entry_that_cant_be_read_is_logged_not_raised() {
    let registry = installed_in(r"C:\Apps\Bounty Board\");
    registry.broken.lock().unwrap().push(Hive::CurrentUser);
    let app = Path::new(r"C:\Apps\Bounty Board\app");
    let (recorded, logs) = logs_at(Level::WARN, || {
        record_version(registry.as_ref(), UNINSTALL_KEY, app, "0.18.0")
    });
    assert!(!recorded);
    assert!(
        logs.contains("the installed-app record in HKCU can't be read: access denied"),
        "{logs}"
    );
}

#[test]
fn test_nothing_is_recorded_for_a_key_no_installer_wrote() {
    // Under a key no installer writes, on a scratch registry: the user's own registry is never read by a test.
    let key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{00000000-0000-0000-0000-0B0A7DB0A7D0}_is1";
    let scratch = crate::registry::ScratchKey::new("installed");
    let registry = scratch.registry();
    assert!(!record_version(
        &registry,
        key,
        Path::new(r"C:\Apps\Bounty Board\app"),
        "0.18.0"
    ));
}

fn mutex_exists(name: &str) -> bool {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
    };
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    // SAFETY: the name is NUL-ended; a handle that opens is closed at once.
    unsafe {
        let handle = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide.as_ptr());
        if handle.is_null() {
            return false;
        }
        CloseHandle(handle);
        true
    }
}

#[test]
fn test_the_mark_exists_from_hold_to_release() {
    let name = "BountyBoard.Test.RunningMark";
    let mut mark = RunningMark::named(name);
    assert!(!mutex_exists(name));
    assert!(mark.hold() && mutex_exists(name));
    assert!(mark.hold(), "holding twice keeps the one handle");
    mark.release();
    assert!(!mutex_exists(name));
    mark.release(); // nothing held: nothing to do
}

#[test]
fn test_two_copies_can_hold_the_mark_and_it_lasts_until_the_last_lets_go() {
    let name = "BountyBoard.Test.RunningMark.Shared";
    let (mut first, mut second) = (RunningMark::named(name), RunningMark::named(name));
    assert!(first.hold() && second.hold());
    first.release();
    assert!(mutex_exists(name));
    drop(second);
    assert!(!mutex_exists(name));
}

#[test]
fn test_a_mark_windows_refuses_is_logged_and_the_app_goes_on() {
    let mut mark = RunningMark::named("Bad\\Name"); // a backslash is not allowed in a mutex name
    let (held, logs) = logs_at(Level::WARN, || mark.hold());
    assert!(!held);
    assert!(
        logs.contains("could not create the mutex Bad\\Name"),
        "{logs}"
    );
    mark.release();
}

#[test]
fn test_the_default_mark_is_the_one_the_installer_looks_for() {
    let mut mark = RunningMark::default();
    assert!(mark.hold() && mutex_exists(RUNNING_MUTEX));
    mark.release();
}

#[test]
fn test_only_the_setups_own_mark_says_whether_a_copy_was_swapped() {
    let app = Path::new(r"C:\Apps\Bounty Board\app");
    let registry = installed_in(r"C:\Apps\Bounty Board\");
    let is_swapped = |folder: &Path| swapped(registry.as_ref(), UNINSTALL_KEY, folder, "1.1.0");
    // 1.0.0's swap writes `DisplayVersion` itself, so that says nothing.
    registry.set(entry(), "DisplayVersion", "1.1.0");
    assert!(is_swapped(app), "installed by a setup older than the mark");
    registry.set(entry(), SETUP_VERSION, "1.0.5");
    assert!(is_swapped(app));
    registry.set(entry(), SETUP_VERSION, "1.1.0");
    assert!(!is_swapped(app), "this version's setup ran");
    registry.set(entry(), SETUP_VERSION, "1.0.5");
    assert!(!is_swapped(Path::new(r"D:\portable")), "no installed copy");
}

#[test]
fn unit_a_setups_mark_that_cant_be_read_says_nothing() {
    /// The record without its mark, which Windows refuses to show.
    struct Unmarked(Arc<MemoryRegistry>);
    impl Registry for Unmarked {
        fn read(&self, key: RegKey<'_>, name: &str) -> io::Result<String> {
            if name == SETUP_VERSION {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            self.0.read(key, name)
        }

        fn write(&self, key: RegKey<'_>, name: &str, value: &str) -> io::Result<()> {
            self.0.write(key, name, value)
        }

        fn delete(&self, key: RegKey<'_>, name: &str) -> io::Result<()> {
            self.0.delete(key, name)
        }

        fn subkeys(&self, key: RegKey<'_>) -> io::Result<Vec<String>> {
            self.0.subkeys(key)
        }
    }
    let registry = Unmarked(installed_in(r"C:\Apps\Bounty Board\"));
    let app = Path::new(r"C:\Apps\Bounty Board\app");
    let (behind, logs) = logs_at(Level::WARN, || {
        swapped(&registry, UNINSTALL_KEY, app, "1.1.0")
    });
    assert!(!behind && logs.contains("can't be read"), "{logs}");
    // It keeps text only, as the trait has it: the numbers are refused and the record stays behind.
    assert!(!record_version(&registry, UNINSTALL_KEY, app, "1.1.0"));
    assert_eq!(shown(&registry.0).as_deref(), Some("0.17.0"));
}
