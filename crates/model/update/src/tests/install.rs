/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.782761
+ Revised: 	2026/12/23 17:23:03.459824
*/

//! `UpdateInstall`: the install's states, its thread, and the new version started before the app quits
//! (`tests/application/test_updates.py`, second half; the folders it reads and cleans are `install_files.rs`'s).

use super::install_world::{Installs, installs};
use crate::{
    install::{DOWNLOAD_THREAD, InstallPhase, MB, STOP_WAIT, UpdateInstall},
    names::EXECUTABLE,
    ports::{FolderAccess, UpdateError, UpdateProblem},
    testing::{Files, Gate, Outcome, release, release_with},
};
use bounty_board_core::log_capture::logs_at;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tracing::Level;

#[test]
fn test_preparing_goes_from_the_folder_check_through_the_download_to_ready() {
    let w = installs();
    let phases = Arc::new(Mutex::new(Vec::new()));
    let (seen, install) = (phases.clone(), w.install.clone());
    w.install.subscribe(move || {
        let state = install.state();
        seen.lock().unwrap().push((state.phase, state.percent()));
    });
    let (state, logs) = logs_at(Level::INFO, || w.install.prepare(&release("0.17.0")));
    assert_eq!(state.phase, InstallPhase::Ready);
    assert_eq!(state.path, Some(w.updates.join("0.17.0").join(EXECUTABLE)));
    let phases = phases.lock().unwrap().clone();
    assert_eq!(
        phases.first().map(|p| p.0),
        Some(InstallPhase::CheckingFolder)
    );
    assert_eq!(phases.last().map(|p| p.0), Some(InstallPhase::Ready));
    let downloading: Vec<_> = phases
        .iter()
        .filter(|(phase, _)| *phase == InstallPhase::Downloading)
        .map(|(_, percent)| *percent)
        .collect();
    assert_eq!(downloading, [None, Some(0), Some(25), Some(50), Some(100)]);
    assert!(
        logs.contains("update 0.17.0: ready") && logs.contains("update 0.17.0: downloading"),
        "{logs}"
    );
}

#[test]
fn test_progress_without_a_size_counts_megabytes() {
    let w = installs();
    *w.downloader.total.lock().unwrap() = None;
    *w.downloader.steps.lock().unwrap() = vec![0, 512 * 1024, 3 * MB, 3 * MB + 10];
    let told = Arc::new(Mutex::new(Vec::new()));
    let (seen, install) = (told.clone(), w.install.clone());
    w.install
        .subscribe(move || seen.lock().unwrap().push(install.state().megabytes()));
    w.install.prepare(&release("0.17.0"));
    let told = told.lock().unwrap();
    assert_eq!(
        told.iter().filter(|mb| **mb == 3).count(),
        1,
        "once per megabyte, not per chunk: {told:?}"
    );
}

#[test]
fn regression_progress_with_a_size_of_nothing_counts_megabytes() {
    // Python tests `if total`: a declared size of 0 is no size, so the megabytes tell the listeners.
    let w = installs();
    *w.downloader.total.lock().unwrap() = Some(0);
    *w.downloader.steps.lock().unwrap() = vec![0, 512 * 1024, MB, 2 * MB, 2 * MB + 10];
    let told = Arc::new(Mutex::new(Vec::new()));
    let (seen, install) = (told.clone(), w.install.clone());
    w.install
        .subscribe(move || seen.lock().unwrap().push(install.state().megabytes()));
    w.install.prepare(&release("0.17.0"));
    let told = told.lock().unwrap();
    for mb in [1, 2] {
        assert_eq!(
            told.iter().filter(|seen| **seen == mb).count(),
            1,
            "{mb} MB told once: {told:?}"
        );
    }
}

#[test]
fn test_an_app_folder_only_an_administrator_can_write_is_updated_too() {
    let w = installs();
    *w.installer.access.lock().unwrap() = FolderAccess::NeedsAdmin;
    let (state, logs) = logs_at(Level::INFO, || w.install.prepare(&release("0.17.0")));
    assert_eq!(state.phase, InstallPhase::Ready);
    assert!(logs.contains("needs administrator rights"), "{logs}");
    assert!(
        w.install.restart(&mut || true),
        "the installer asks Windows"
    );
    assert_eq!(w.installer.started().len(), 1);
}

#[test]
fn test_an_app_folder_that_cant_be_written_fails_before_downloading() {
    let w = installs();
    *w.installer.access.lock().unwrap() = FolderAccess::Refused;
    let state = w.install.prepare(&release("0.17.0"));
    assert_eq!(
        (state.phase, state.problem),
        (InstallPhase::Failed, Some(UpdateProblem::NotWritable))
    );
    assert_eq!(state.path, Some(w.app.clone()));
    assert!(w.downloader.calls().is_empty());
}

#[test]
fn test_a_download_failure_is_kept_in_the_state_and_logged() {
    let w = installs();
    w.downloader.set_outcome(Outcome::Fail(UpdateError::new(
        UpdateProblem::Damaged,
        "checksum mismatch",
    )));
    let (state, logs) = logs_at(Level::WARN, || w.install.prepare(&release("0.17.0")));
    assert_eq!(
        (state.phase, state.problem),
        (InstallPhase::Failed, Some(UpdateProblem::Damaged))
    );
    assert!(logs.contains("checksum mismatch"), "{logs}");
}

#[test]
fn test_a_release_refused_as_unsigned_fails_the_install_before_anything_is_ready() {
    let w = installs();
    let refusal = UpdateError::new(
        UpdateProblem::Unsigned,
        "version 0.17.0: it has no .minisig file",
    );
    w.downloader.set_outcome(Outcome::Fail(refusal));
    let (state, logs) = logs_at(Level::WARN, || {
        w.install.prepare(&release_with("0.17.0", Files::Unsigned))
    });
    assert_eq!(
        (state.phase, state.problem),
        (InstallPhase::Failed, Some(UpdateProblem::Unsigned))
    );
    assert!(state.path.is_none() && w.install.state() == state);
    assert!(logs.contains("it has no .minisig file"), "{logs}");
    assert!(!w.install.restart(&mut || true));
}

#[test]
fn test_install_prepares_on_a_thread_of_its_own_and_only_once_at_a_time() {
    let w = installs();
    let gate = Gate::default();
    *w.downloader.hold.lock().unwrap() = Some(gate.clone());
    assert!(w.install.install(&release("0.17.0")));
    assert!(w.install.state().busy() && !w.install.install(&release("0.17.0")));
    assert_eq!(
        w.install.download_thread().map(|t| t.0).as_deref(),
        Some(DOWNLOAD_THREAD)
    );
    gate.open();
    w.install.join();
    assert_eq!(w.install.state().phase, InstallPhase::Ready);
    assert_eq!(w.downloader.calls().len(), 1);
}

#[test]
fn regression_a_bug_on_the_download_thread_fails_the_install_instead_of_leaving_it_busy() {
    // A bug other than an `UpdateError` used to end the thread with the state still downloading, so Install
    // stayed greyed out ("Downloading…") until the app was restarted.
    let w = installs();
    w.downloader
        .set_outcome(Outcome::Panic("KeyError: boom".to_owned()));
    let (started, logs) = logs_at(Level::ERROR, || {
        let started = w.install.install(&release("0.17.0"));
        w.install.join();
        started
    });
    let state = w.install.state();
    assert!(started && !state.busy());
    assert_eq!(
        (state.phase, state.problem),
        (InstallPhase::Failed, Some(UpdateProblem::Unexpected))
    );
    assert!(
        logs.contains("unexpected error") && logs.contains("KeyError"),
        "{logs}"
    );
    w.downloader.set_outcome(Outcome::Finish);
    assert!(
        w.install.install(&release("0.17.0")),
        "it can be tried again at once"
    );
    w.install.join();
    assert_eq!(w.install.state().phase, InstallPhase::Ready);
}

#[test]
fn test_stopping_ends_a_running_download() {
    let w = installs();
    let gate = Gate::default();
    *w.downloader.hold.lock().unwrap() = Some(gate.clone());
    w.install.install(&release("0.17.0"));
    gate.open();
    w.install.stop();
    assert!(
        w.install
            .download_thread()
            .is_none_or(|(_, running)| !running)
    );
}

#[test]
fn test_restart_starts_the_helper_before_quitting() {
    let w = installs();
    w.install.prepare(&release("0.17.0"));
    let order = w.installer.order.clone();
    assert!(w.install.restart(&mut || {
        order.lock().unwrap().push("quit");
        true
    }));
    assert_eq!(w.installer.order(), ["helper", "quit"]);
    let prepared = w.install.state().path.unwrap();
    assert_eq!(
        w.installer.started(),
        [(prepared, w.app.clone(), "0.16.1".to_owned())]
    );
}

#[test]
fn test_restart_with_nothing_ready_does_nothing() {
    let w = installs();
    let mut quits = 0;
    assert!(!w.install.restart(&mut || {
        quits += 1;
        true
    }));
    assert!(w.installer.started().is_empty() && quits == 0);
}

#[test]
fn test_a_helper_that_wont_start_keeps_the_app_running_and_says_why() {
    let w = installs();
    w.install.prepare(&release("0.17.0"));
    *w.installer.error.lock().unwrap() =
        Some(UpdateError::new(UpdateProblem::Start, "Access is denied"));
    let mut quits = 0;
    assert!(!w.install.restart(&mut || {
        quits += 1;
        true
    }));
    assert_eq!(quits, 0);
    assert_eq!(w.install.state().problem, Some(UpdateProblem::Start));
}

#[test]
fn test_an_app_that_wont_quit_is_logged() {
    let w = installs();
    w.install.prepare(&release("0.17.0"));
    let (restarted, logs) = logs_at(Level::ERROR, || w.install.restart(&mut || false));
    assert!(restarted);
    assert!(logs.contains("could not be quit"), "{logs}");
}

#[test]
fn test_install_is_offered_only_packaged_and_with_both_files() {
    let w = installs();
    assert!(w.install.offers(Some(&release("0.17.0"))) && w.install.supported());
    assert!(!w.install.offers(Some(&release_with("0.17.0", Files::None))));
    assert!(!w.install.offers(None));
    *w.installer.app.lock().unwrap() = None;
    assert!(!w.install.offers(Some(&release("0.17.0"))) && !w.install.supported());
}

#[test]
fn test_a_listener_that_fails_is_logged_and_the_state_still_moves() {
    let w = installs();
    w.install.subscribe(|| panic!("listener bug"));
    let (state, logs) = logs_at(Level::ERROR, || w.install.prepare(&release("0.17.0")));
    assert_eq!(state.phase, InstallPhase::Ready);
    assert!(logs.contains("update listener failed"), "{logs}");
}

#[test]
fn test_a_stop_during_the_download_is_logged_quietly() {
    let w = installs();
    w.downloader.set_outcome(Outcome::Fail(UpdateError::new(
        UpdateProblem::Cancelled,
        "stopped",
    )));
    let (_, logs) = logs_at(Level::WARN, || w.install.prepare(&release("0.17.0")));
    assert_eq!(logs, "");
}

/// Holds a download, stops the app with `install`, and gives what was logged at ERROR.
fn stop_while_stuck(w: &Installs, install: &UpdateInstall) -> String {
    let gate = Gate::default();
    *w.downloader.hold.lock().unwrap() = Some(gate.clone());
    install.install(&release("0.17.0"));
    let ((), logs) = logs_at(Level::ERROR, || install.stop());
    gate.open();
    install.join();
    logs
}

#[test]
fn test_a_download_that_wont_stop_is_logged() {
    let w: Installs = installs();
    assert_eq!(STOP_WAIT, Duration::from_secs(10));
    let logs = stop_while_stuck(&w, &w.install);
    assert!(logs.contains("did not stop within 10 s"), "{logs}");
}

#[test]
fn unit_the_wait_for_a_stuck_download_is_named_in_its_log_line() {
    let w: Installs = installs();
    let install = w.install.clone().with_stop_wait(Duration::from_secs(1));
    let logs = stop_while_stuck(&w, &install);
    assert!(
        logs.contains("the update download did not stop within 1 s"),
        "{logs}"
    );
}

#[test]
fn unit_the_install_says_which_folder_it_prepares_updates_in() {
    let w = installs();
    assert_eq!(w.install.updates_dir(), w.updates);
    assert_eq!(
        w.install.clone().updates_dir(),
        w.updates,
        "clones share it"
    );
}
