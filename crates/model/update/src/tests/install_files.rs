/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.868552
+ Revised: 	2026/12/22 15:48:38.749856
*/

//! `UpdateInstall` and the updates folder: a prepared version found again at the next start, the 0.x helper's
//! record of a failure, and the clean-up of what earlier updates left (`tests/application/test_updates.py`).

use super::install_world::{installs, prepared};
use crate::{
    install::{CLEANUP_THREAD, FailedUpdate, InstallPhase, RESULT_FILE, UpdateInstall},
    names::EXECUTABLE,
    ports::UpdateProblem,
    testing::FakeUpdateInstaller,
};
use bounty_board_core::log_capture::logs_at;
use std::{fs, sync::Arc};
use tracing::Level;

fn names(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn test_a_version_prepared_by_an_earlier_run_is_ready_at_the_next_start() {
    let w = installs();
    for version in ["0.17.0", "0.18.0", "0.16.0"] {
        prepared(&w.updates, version);
    }
    fs::create_dir_all(w.updates.join("0.19.0")).unwrap(); // started, without the program: not ready
    let state = w.restarted().state();
    assert_eq!(
        (state.phase, state.version.as_str()),
        (InstallPhase::Ready, "0.18.0")
    );
    assert_eq!(state.path, Some(w.updates.join("0.18.0").join(EXECUTABLE)));
}

#[test]
fn test_from_source_a_prepared_folder_is_ignored() {
    let w = installs();
    prepared(&w.updates, "0.17.0");
    let from_source = UpdateInstall::new(
        w.downloader.clone(),
        Arc::new(FakeUpdateInstaller::new(None)),
        &w.updates,
        "0.16.1",
    );
    assert_eq!(from_source.state().phase, InstallPhase::Idle);
}

#[test]
fn test_last_result_reads_and_deletes_the_helpers_record() {
    let w = installs();
    fs::create_dir_all(&w.updates).unwrap();
    let record = r#"{"ok": false, "version": "0.17.0", "problem": "busy", "detail": "in use"}"#;
    fs::write(w.updates.join(RESULT_FILE), record).unwrap();
    let expected = FailedUpdate {
        version: "0.17.0".to_owned(),
        problem: UpdateProblem::Busy,
        detail: "in use".to_owned(),
    };
    assert_eq!(w.install.last_result(), Some(expected));
    assert!(!w.updates.join(RESULT_FILE).exists() && w.install.last_result().is_none());
}

#[test]
fn test_an_unreadable_record_still_tells_of_a_failed_update() {
    for content in ["not json", "[]", r#"{"problem": "made up"}"#] {
        let w = installs();
        fs::create_dir_all(&w.updates).unwrap();
        fs::write(w.updates.join(RESULT_FILE), content).unwrap();
        let failed = w.install.last_result();
        assert_eq!(
            failed.map(|f| f.problem),
            Some(UpdateProblem::Copy),
            "{content}"
        );
        assert!(!w.updates.join(RESULT_FILE).exists(), "{content}");
    }
}

#[test]
fn test_clean_up_deletes_the_old_folder_and_stale_versions_but_keeps_a_newer_one() {
    let w = installs();
    let left = w.app.with_file_name("Bounty Board.previous");
    fs::create_dir(&left).unwrap();
    *w.installer.left.lock().unwrap() = Some(left.clone());
    for version in ["0.16.0", "0.16.1", "0.17.0"] {
        fs::create_dir_all(w.updates.join(version)).unwrap();
    }
    w.install.clean_up_now();
    assert!(!left.exists());
    assert_eq!(names(&w.updates), ["0.17.0"]);
}

#[test]
fn regression_each_start_settles_the_running_version_with_the_system_before_the_clean_up() {
    let w = installs();
    w.install.clean_up_now();
    assert_eq!(*w.installer.settled.lock().unwrap(), ["0.16.1"]);
    let from_source = Arc::new(FakeUpdateInstaller::new(None));
    UpdateInstall::new(
        w.downloader.clone(),
        from_source.clone(),
        &w.updates,
        "0.16.1",
    )
    .clean_up_now();
    assert!(
        from_source.settled.lock().unwrap().is_empty(),
        "a build from source has no record"
    );
}

#[test]
fn regression_a_leftover_file_is_deleted_too() {
    // The program an update moved aside is a file (`bounty-board.exe.previous`), not a folder.
    let w = installs();
    let left = w.app.join("bounty-board.exe.previous");
    fs::write(&left, b"MZ old").unwrap();
    *w.installer.left.lock().unwrap() = Some(left.clone());
    w.install.clean_up_now();
    assert!(!left.exists());
}

#[test]
fn regression_clean_up_leaves_folders_that_are_not_versions() {
    // Every folder not named as a newer version was deleted, whatever it was.
    let w = installs();
    fs::create_dir_all(w.updates.join("notes")).unwrap();
    fs::create_dir(w.updates.join("0.1.0")).unwrap();
    w.install.clean_up_now();
    assert_eq!(names(&w.updates), ["notes"]);
}

#[test]
fn test_clean_up_runs_on_a_thread_of_its_own() {
    let w = installs();
    let handle = w.install.clean_up().unwrap();
    assert_eq!(handle.thread().name(), Some(CLEANUP_THREAD));
    handle.join().unwrap();
}

#[cfg(windows)]
#[test]
fn test_a_folder_that_wont_delete_is_logged_and_left_for_the_next_start() {
    let w = installs();
    prepared(&w.updates, "0.16.0");
    let held = super::install_world::refusals::held(&w.updates.join("0.16.0").join(EXECUTABLE));
    let ((), logs) = logs_at(Level::WARN, || w.install.clean_up_now());
    drop(held);
    assert!(logs.contains("tried again at the next start"), "{logs}");
    assert!(w.updates.join("0.16.0").exists());
}

#[cfg(windows)]
#[test]
fn test_a_record_that_wont_delete_is_still_read() {
    let w = installs();
    fs::create_dir_all(&w.updates).unwrap();
    let record = w.updates.join(RESULT_FILE);
    fs::write(&record, r#"{"version": "0.17.0", "problem": "copy"}"#).unwrap();
    let held = super::install_world::refusals::held(&record);
    let (failed, logs) = logs_at(Level::WARN, || w.install.last_result());
    drop(held);
    assert_eq!(failed.map(|f| f.version).as_deref(), Some("0.17.0"));
    assert!(logs.contains("could not delete"), "{logs}");
}

#[cfg(windows)]
#[test]
fn test_an_updates_folder_that_cant_be_listed_is_logged() {
    let w = installs();
    fs::create_dir_all(&w.updates).unwrap();
    let denied = super::install_world::refusals::Unlisted::deny(&w.updates);
    // Said first, so a failure tells a folder Windows still lets this run list from warnings that went unheard.
    assert!(fs::read_dir(&w.updates).is_err(), "the listing is refused");
    let (pending, logs) = logs_at(Level::WARN, || {
        w.install.clean_up_now();
        w.restarted().state()
    });
    drop(denied);
    assert_eq!(pending.phase, InstallPhase::Idle);
    assert!(logs.contains("could not list"), "{logs}");
    assert!(
        logs.contains("could not look for a prepared update"),
        "{logs}"
    );
}

#[test]
fn test_an_updates_folder_with_nothing_newer_prepared_offers_nothing() {
    let w = installs();
    prepared(&w.updates, "0.16.0");
    assert_eq!(w.restarted().state().phase, InstallPhase::Idle);
}

#[test]
fn test_with_no_updates_folder_yet_clean_up_and_stop_do_nothing() {
    let w = installs();
    w.install.clean_up_now();
    w.install.stop();
    assert!(!w.updates.exists() && w.install.download_thread().is_none());
}
