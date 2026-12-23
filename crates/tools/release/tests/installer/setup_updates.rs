/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 08:12:17.844323
+ Revised: 	2026/12/23 15:00:26.941616
*/

//! An installed copy updated through the new version's setup, as the app starts it while it closes
//! (`update/setup.rs`): the setup waits for the closing copy (its mark, then its process), installs over it as a fresh
//! install would even while another process of the old program is still ending, deletes the note and opens the app
//! again; a copy that never closes makes it stop before changing anything, the note kept. The closing copy is a real
//! process running from the install's `bounty-board.exe`, so the file is held as the app holds it (`setup_world.rs`).

use super::{
    setup_world::{NEWER, Running, finished_log, kept_failing_setup, kept_setup, updater},
    support::{
        TEST_MUTEX, VERSION, files, fresh_install, start_menu_entry, tree, uninstall_values,
    },
};
use bounty_board_update::{UpdateInstaller, install::SETUP_NOTE, names::Build};
use bounty_board_windows::{installed::RunningMark, packaged::EXECUTABLE, update::previous_of};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

/// What a finished update leaves: the new version in the record and the folder, its shortcut, the note gone, and the
/// app opened again (the stand-in is no real program, so opening it fails: the setup tried, on the installed one).
fn assert_updated(installed: &Path, app: &Path, updates: &Path, log: &str) {
    assert_eq!(
        uninstall_values().unwrap()["DisplayVersion"],
        NEWER,
        "{log}"
    );
    assert_eq!(
        fs::read(app.join(EXECUTABLE)).unwrap(),
        b"MZ 9.8.8",
        "{log}"
    );
    assert!(
        start_menu_entry().is_file(),
        "its shortcut, as a fresh install leaves it"
    );
    assert!(installed.join("unins000.exe").is_file());
    assert!(!updates.join(SETUP_NOTE).exists(), "{log}");
    let reopened = format!("reopen {}", app.join(EXECUTABLE).display());
    assert!(log.contains(&reopened), "{log}");
}

#[test]
fn test_an_installed_copy_updates_through_its_setup_once_it_has_closed() {
    let Some(fresh) = fresh_install() else { return };
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let updates = installed
        .folder
        .parent()
        .unwrap()
        .join("data")
        .join("updates");
    let kept = kept_setup(&updates);
    let mut copy = Running::from(&app);
    let updater = updater(&app, copy.pid(), Duration::from_secs(60));
    assert_eq!(updater.build(), Build::Setup);
    let mut mark = RunningMark::named(TEST_MUTEX);
    assert!(mark.hold());
    updater.start(&kept, &app, VERSION).unwrap();
    assert!(
        updates.join(SETUP_NOTE).is_file(),
        "the note is written before the setup runs"
    );
    std::thread::sleep(Duration::from_secs(2));
    mark.release();
    // The mark goes a moment before the process ends: the setup waits for the process too.
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(
        uninstall_values().unwrap()["DisplayVersion"],
        VERSION,
        "it waits for the copy"
    );
    copy.end();
    let log = finished_log(&updates);
    assert_updated(&installed.folder, &app, &updates, &log);
    assert_eq!(tree(&app), files(&[("bounty-board.exe", "MZ 9.8.8")]));
    assert!(!kept_program(&installed.folder).exists(), "{log}");
}

/// Where the setup keeps the old program until the install has finished.
fn kept_program(installed: &Path) -> PathBuf {
    previous_of(&installed.join(EXECUTABLE))
}

/// A page or sign-in window of the copy that closed may still be ending: the old program is moved aside, not in the
/// way, and the new version deletes it at its start.
#[test]
fn test_a_process_of_the_old_program_still_ending_doesnt_stop_the_setup() {
    let Some(fresh) = fresh_install() else { return };
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let updates = installed
        .folder
        .parent()
        .unwrap()
        .join("data")
        .join("updates");
    let kept = kept_setup(&updates);
    let mut ending = Running::from(&app);
    let updater = updater(&app, 0, Duration::from_secs(10));
    updater.start(&kept, &app, VERSION).unwrap();
    let log = finished_log(&updates);
    assert_eq!(updater.leftovers(), [kept_program(&installed.folder)]);
    ending.end();
    assert!(log.contains("moved the old program aside"), "{log}");
    assert_updated(&installed.folder, &app, &updates, &log);
}

/// The app folder is emptied before the new program is copied in, and Inno Setup's rollback doesn't bring it back.
#[test]
fn regression_an_install_that_fails_part_way_puts_the_old_program_back_and_opens_it() {
    let Some(fresh) = fresh_install() else { return };
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let updates = installed
        .folder
        .parent()
        .unwrap()
        .join("data")
        .join("updates");
    let kept = kept_failing_setup(&updates);
    let before = tree(&app);
    updater(&app, 0, Duration::from_secs(10))
        .start(&kept, &app, VERSION)
        .unwrap();
    let log = finished_log(&updates);
    assert_eq!(tree(&app), before, "{log}");
    assert!(log.contains("put the old program back"), "{log}");
    let reopened = format!("reopen {}", app.join(EXECUTABLE).display());
    assert!(log.contains(&reopened), "{log}");
    assert!(!kept_program(&installed.folder).exists(), "{log}");
    assert_eq!(uninstall_values().unwrap()["DisplayVersion"], VERSION);
    assert!(start_menu_entry().is_file(), "its shortcut stays");
    assert!(
        updates.join(SETUP_NOTE).is_file(),
        "the next start tells of it"
    );
}

#[test]
fn test_a_copy_that_never_closes_stops_the_setup_before_it_changes_anything() {
    let Some(fresh) = fresh_install() else { return };
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let updates = installed
        .folder
        .parent()
        .unwrap()
        .join("data")
        .join("updates");
    let kept = kept_setup(&updates);
    let copy = Running::from(&app);
    let program = fs::read(app.join(EXECUTABLE)).unwrap();
    updater(&app, copy.pid(), Duration::from_secs(2))
        .start(&kept, &app, VERSION)
        .unwrap();
    let log = finished_log(&updates);
    drop(copy);
    assert!(log.contains("the closing copy is still running"), "{log}");
    assert!(!log.contains("reopen"), "the copy still runs: {log}");
    assert_eq!(uninstall_values().unwrap()["DisplayVersion"], VERSION);
    assert_eq!(
        fs::read(app.join(EXECUTABLE)).unwrap(),
        program,
        "left as it was"
    );
    assert!(
        updates.join(SETUP_NOTE).is_file(),
        "the next start tells of it"
    );
}
