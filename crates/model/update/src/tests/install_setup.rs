/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 08:08:15.743674
+ Revised: 	2026/12/24 19:21:26.122260
*/

//! An installed copy, which takes the setup: only a prepared setup is ready at the next start, and a setup that
//! stopped part-way (its note still there) is told once, naming its log.

use super::install_world::{installs, prepared};
use crate::{
    install::{FailedUpdate, InstallPhase, RESULT_FILE, SETUP_LOG, SETUP_NOTE},
    names::{Build, SETUP_KEPT},
    notice::UpdateWords,
    ports::UpdateProblem,
    testing::fake_prepared,
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_i18n::{LANGUAGES, Translator};
use std::fs;
use tracing::Level;

#[test]
fn test_an_installed_copy_finds_only_a_prepared_setup_ready() {
    let w = installs();
    *w.installer.build.lock().unwrap() = Build::Setup;
    prepared(&w.updates, "0.18.0"); // the portable program: not this copy's
    assert_eq!(w.restarted().state().phase, InstallPhase::Idle);
    let folder = w.updates.join("0.17.0");
    fs::create_dir_all(&folder).unwrap();
    fake_prepared(&folder.join(SETUP_KEPT), b"MZ setup").unwrap();
    let state = w.restarted().state();
    assert_eq!(
        (state.phase, state.version.as_str()),
        (InstallPhase::Ready, "0.17.0")
    );
    assert_eq!(state.path, Some(folder.join(SETUP_KEPT)));
}

#[test]
fn test_a_setup_that_stopped_part_way_is_told_once_with_its_log() {
    let w = installs();
    fs::create_dir_all(&w.updates).unwrap();
    fs::write(
        w.updates.join(SETUP_NOTE),
        r#"{"version": "0.17.0", "from": "0.16.1"}"#,
    )
    .unwrap();
    fs::write(
        w.updates.join(SETUP_LOG),
        "Starting\nInstalling\nError: the file is in use\n\n",
    )
    .unwrap();
    fs::write(
        w.updates.join(RESULT_FILE),
        r#"{"version": "0.15.0", "problem": "busy"}"#,
    )
    .unwrap();
    let (failed, logs) = logs_at(Level::WARN, || w.install.last_result());
    let log = w.updates.join(SETUP_LOG);
    let expected = FailedUpdate {
        version: "0.17.0".to_owned(),
        problem: UpdateProblem::Setup,
        detail: log.display().to_string(),
    };
    assert_eq!(failed, Some(expected));
    assert!(logs.contains("Error: the file is in use"), "{logs}");
    assert!(!w.updates.join(SETUP_NOTE).exists(), "told once");
    assert!(log.exists(), "the log stays for the user to read");
    // The 0.x helper's record waits for the next start.
    assert_eq!(
        w.install.last_result().map(|failed| failed.problem),
        Some(UpdateProblem::Busy)
    );
    assert_eq!(w.install.last_result(), None);
}

/// Told to run the setup by hand, the user did: the version it installed said its own update had failed.
#[test]
fn regression_a_note_of_the_version_now_running_is_no_failure() {
    let w = installs();
    fs::create_dir_all(&w.updates).unwrap();
    fs::write(
        w.updates.join(SETUP_NOTE),
        r#"{"version": "0.16.1", "from": "0.16.0"}"#,
    )
    .unwrap();
    assert_eq!(w.install.last_result(), None);
    assert!(!w.updates.join(SETUP_NOTE).exists());
}

/// The setup of a copy for all users can't tell the app it opens, nor delete the note.
#[test]
fn test_the_note_of_a_setup_for_all_users_tells_of_the_update_once() {
    let w = installs();
    fs::create_dir_all(&w.updates).unwrap();
    let note = w.updates.join(SETUP_NOTE);
    let left = |version: &str, more: &str| {
        let text = format!(r#"{{"version": "{version}", "from": "0.16.0"{more}}}"#);
        fs::write(&note, text).unwrap();
    };
    assert_eq!(w.install.updated_by_setup(), None, "no note");
    left("0.16.1", r#", "all_users": true"#);
    assert_eq!(w.install.updated_by_setup().as_deref(), Some("0.16.0"));
    assert!(!note.exists());
    assert_eq!(w.install.updated_by_setup(), None);
    // One for this user alone tells the app itself, and one for another version didn't install it.
    for (version, more) in [("0.16.1", ""), ("0.17.0", r#", "all_users": true"#)] {
        left(version, more);
        assert_eq!(w.install.updated_by_setup(), None);
        assert!(note.exists());
    }
}

#[test]
fn test_a_setup_for_all_users_that_stopped_names_the_log_its_note_does() {
    let w = installs();
    fs::create_dir_all(&w.updates).unwrap();
    let log = w.updates.with_file_name("shared.log");
    fs::write(&log, "Error: the disk is full").unwrap();
    let note =
        serde_json::json!({"version": "0.17.0", "from": "0.16.1", "log": log, "all_users": true});
    fs::write(w.updates.join(SETUP_NOTE), note.to_string()).unwrap();
    let (failed, logs) = logs_at(Level::WARN, || w.install.last_result());
    assert_eq!(failed.expect("told").detail, log.display().to_string());
    assert!(logs.contains("the disk is full"), "{logs}");
}

#[test]
fn test_a_note_without_a_log_or_a_version_is_still_told() {
    let w = installs();
    fs::create_dir_all(&w.updates).unwrap();
    fs::write(w.updates.join(SETUP_NOTE), "not json").unwrap();
    let (failed, logs) = logs_at(Level::WARN, || w.install.last_result());
    let failed = failed.expect("told");
    assert_eq!(
        (failed.problem, failed.version.as_str()),
        (UpdateProblem::Setup, "")
    );
    assert!(logs.contains("it wrote no log"), "{logs}");
}

#[test]
fn test_the_failure_names_the_setups_log_in_every_language() {
    let failed = FailedUpdate {
        version: "1.0.1".to_owned(),
        problem: UpdateProblem::Setup,
        detail: r"C:\data\updates\setup.log".to_owned(),
    };
    let translator = Translator::bundled();
    for (language, _) in LANGUAGES {
        translator.choose(language);
        let text = UpdateWords::new(&translator).failed_update(&failed);
        assert!(
            text.contains(r"C:\data\updates\setup.log") && text.contains("1.0.1"),
            "{language}: {text}"
        );
    }
}

/// A note that can't be read or deleted (here a folder in its place) still tells of the setup, and says why.
#[test]
fn regression_a_note_that_cant_be_read_is_still_told_and_logged() {
    let w = installs();
    fs::create_dir_all(w.updates.join(SETUP_NOTE)).unwrap();
    let (failed, logs) = logs_at(Level::WARN, || w.install.last_result());
    assert_eq!(
        failed.map(|failed| failed.problem),
        Some(UpdateProblem::Setup)
    );
    assert!(
        logs.contains("could not read") && logs.contains("could not delete"),
        "{logs}"
    );
}
