/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.426445
+ Revised: 	2026/12/16 01:03:14.174740
*/

//! The edges of the updater the ported cases don't reach: a record that can't be read, the keys and target a
//! debug build takes from its environment, and the fakes' own failures.

use super::install_world::installs;
use crate::{
    install::{InstallPhase, RESULT_FILE},
    names::{RELEASE_TARGET_ENV, TARGET, release_target},
    ports::{UpdateDownloader, UpdateProblem, Watch},
    signature::{KEY_ENV, RELEASE_KEYS, hashes::FileHasher, release_keys},
    testing::{FakeUpdateDownloader, release},
};
use bounty_board_core::{StopSignal, log_capture::logs_at};
use std::{fs, io::Write, sync::Mutex};
use tracing::Level;

/// The variables a debug build reads: one test at a time sets them.
pub(super) static ENVIRONMENT: Mutex<()> = Mutex::new(());

#[test]
fn unit_every_phase_has_the_python_apps_name() {
    let names = [
        (InstallPhase::Idle, "idle"),
        (InstallPhase::CheckingFolder, "checking-folder"),
        (InstallPhase::Downloading, "downloading"),
        (InstallPhase::Ready, "ready"),
        (InstallPhase::Failed, "failed"),
    ];
    for (phase, name) in names {
        assert_eq!(phase.name(), name);
    }
}

#[test]
fn unit_a_record_that_cant_be_read_is_a_failed_copy_and_logged() {
    let w = installs();
    fs::create_dir_all(w.updates.join(RESULT_FILE)).unwrap();
    let (failed, logs) = logs_at(Level::WARN, || w.install.last_result());
    let failed = failed.unwrap();
    assert_eq!(
        (failed.problem, failed.version.as_str()),
        (UpdateProblem::Copy, "")
    );
    assert!(
        logs.contains("could not read") && logs.contains("could not delete"),
        "{logs}"
    );
}

#[test]
fn unit_a_record_field_that_isnt_text_is_written_as_text() {
    let w = installs();
    fs::create_dir_all(&w.updates).unwrap();
    fs::write(
        w.updates.join(RESULT_FILE),
        r#"{"version": 17, "problem": "nonsense", "detail": null}"#,
    )
    .unwrap();
    let failed = w.install.last_result().unwrap();
    assert_eq!(
        (failed.version.as_str(), failed.detail.as_str()),
        ("17", "None"),
        "as Python's str() writes them"
    );
    fs::write(
        w.updates.join(RESULT_FILE),
        r#"{"version": true, "detail": [1.0, "a", false]}"#,
    )
    .unwrap();
    let failed = w.install.last_result().unwrap();
    assert_eq!(
        (failed.version.as_str(), failed.detail.as_str()),
        ("True", "[1.0, 'a', False]")
    );
    assert_eq!(
        failed.problem,
        UpdateProblem::Copy,
        "an unknown problem is a failed copy"
    );
}

#[test]
fn unit_a_debug_build_takes_its_key_and_target_from_the_environment() {
    let _one = ENVIRONMENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(
        release_keys(),
        RELEASE_KEYS
            .iter()
            .map(|key| (*key).to_owned())
            .collect::<Vec<_>>()
    );
    assert_eq!(release_target(), None);
    // SAFETY: the tests that set these hold ENVIRONMENT; they are taken out again below.
    unsafe {
        std::env::set_var(KEY_ENV, "ab".repeat(32));
        std::env::set_var(RELEASE_TARGET_ENV, TARGET);
    }
    let (keys, target) = (release_keys(), release_target());
    // SAFETY: as above.
    unsafe {
        std::env::remove_var(KEY_ENV);
        std::env::set_var(RELEASE_TARGET_ENV, "plan9-mips");
    }
    let (unknown, logs) = logs_at(Level::WARN, release_target);
    // SAFETY: as above.
    unsafe { std::env::set_var(RELEASE_TARGET_ENV, "") };
    let (empty, quiet) = logs_at(Level::WARN, release_target);
    // SAFETY: as above.
    unsafe { std::env::remove_var(RELEASE_TARGET_ENV) };
    assert_eq!(
        (keys, target, unknown, empty),
        (vec!["ab".repeat(32)], Some(TARGET), None, None)
    );
    // A value naming no target is said, not dropped in silence; an empty one is no value.
    assert!(
        logs.contains(r#"unknown BOUNTY_BOARD_RELEASE_TARGET "plan9-mips" at run time"#),
        "{logs}"
    );
    assert!(quiet.is_empty(), "{quiet}");
}

#[test]
fn unit_the_hasher_is_a_writer_with_nothing_to_flush() {
    let mut hasher = FileHasher::default();
    std::io::copy(&mut &b"abc"[..], &mut hasher).unwrap();
    hasher.flush().unwrap();
    assert_eq!(
        hasher.finish().checksum,
        blake3::hash(b"abc").to_hex().as_str()
    );
}

#[test]
fn unit_the_fake_downloader_reports_a_folder_it_cant_make_as_a_disk_problem() {
    let folder = tempfile::tempdir().unwrap();
    let in_the_way = folder.path().join("updates");
    fs::write(&in_the_way, b"a file").unwrap();
    let stop = StopSignal::new();
    let watch = Watch {
        progress: &mut |_, _| {},
        stop: &stop,
    };
    let error = FakeUpdateDownloader::default()
        .download(&release("0.17.0"), &in_the_way.join("0.17.0"), watch)
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Disk);
}

#[test]
fn unit_a_panic_with_a_formatted_message_keeps_it() {
    let payload: Box<dyn std::any::Any + Send> = Box::new(format!("gone at {}", 3));
    assert_eq!(crate::feeds::panic_text(payload.as_ref()), "gone at 3");
    let other: Box<dyn std::any::Any + Send> = Box::new(7_u8);
    assert_eq!(crate::feeds::panic_text(other.as_ref()), "a panic");
}

#[test]
fn unit_a_copy_without_an_app_folder_cannot_update() {
    let w = installs();
    *w.installer.app.lock().unwrap() = None;
    let state = w.install.prepare(&release("0.17.0"));
    assert_eq!(
        (state.phase, state.problem),
        (InstallPhase::Failed, Some(UpdateProblem::NotWritable))
    );
    assert!(w.downloader.calls().is_empty());
}

/// A thread starter that refuses every thread, as Windows does when it is out of resources.
fn no_threads(
    _: &str,
    _: Box<dyn FnOnce() + Send>,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    Err(std::io::Error::other("no more threads"))
}

#[test]
fn unit_a_download_thread_that_wont_start_is_a_failure_the_user_can_retry() {
    let w = installs();
    let install = w.install.clone().with_thread_starter(no_threads);
    let (started, logs) = logs_at(Level::WARN, || install.install(&release("0.17.0")));
    assert!(started);
    let state = install.state();
    assert_eq!(
        (state.phase, state.problem, state.version.as_str()),
        (
            InstallPhase::Failed,
            Some(UpdateProblem::Unexpected),
            "0.17.0"
        )
    );
    assert!(logs.contains("no more threads"), "{logs}");
    assert!(install.download_thread().is_none());
    assert!(w.downloader.calls().is_empty());
}

#[test]
fn unit_a_clean_up_thread_that_wont_start_is_logged_and_returned() {
    let w = installs();
    let install = w.install.clone().with_thread_starter(no_threads);
    let (started, logs) = logs_at(Level::WARN, || install.clean_up());
    assert_eq!(started.unwrap_err().to_string(), "no more threads");
    assert!(
        logs.contains("could not start the clean-up of earlier updates: no more threads"),
        "{logs}"
    );
}

#[test]
fn unit_a_version_part_equals_the_number_it_writes() {
    use crate::version::Part;
    let written = Part::from(17_u64);
    assert!(written == 17_u64);
    assert_eq!(written.to_string(), "17");
    assert!(Part::from_digits("0017").unwrap() == 17_u64);
    assert!(Part::from_digits("18446744073709551616").unwrap() != u64::MAX);
}
