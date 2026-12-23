/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:24:34.778896
+ Revised: 	2026/12/23 17:35:11.675458
*/

//! An installed copy an older updater swapped: its own version's setup is kept at one start and run at the next, once.

use super::install_world::{Installs, installs};
use crate::{
    install::{CAUGHT_UP_FILE, InstallPhase, UpdateInstall},
    names::{Build, SETUP_KEPT},
    ports::{Reopen, UpdateError, UpdateProblem},
    release::Release,
    testing::{Outcome, fake_prepared, release},
};
use bounty_board_core::log_capture::logs_at;
use std::fs;
use tracing::Level;

/// The version the test installs run.
const RUNNING: &str = "0.16.1";

/// An installed copy whose setup never ran for its version.
fn swapped() -> Installs {
    let w = installs();
    *w.installer.build.lock().unwrap() = Build::Setup;
    *w.installer.swapped.lock().unwrap() = true;
    w
}

fn setup_of(version: &str) -> Release {
    Release {
        build: Build::Setup,
        ..release(version)
    }
}

/// The start after the one that kept the setup.
fn next_start(w: &Installs) -> UpdateInstall {
    assert!(w.install.keep_own_setup(&setup_of(RUNNING)));
    w.restarted()
}

#[test]
fn test_a_swapped_copy_keeps_its_own_setup_and_runs_it_once_at_the_next_start() {
    let w = swapped();
    assert!(!w.install.catch_up(Reopen::Window), "none is kept yet");
    let next = next_start(&w);
    let kept = w.updates.join(RUNNING).join(SETUP_KEPT);
    assert_eq!(next.state().phase, InstallPhase::Idle, "never offered");
    assert!(next.catch_up(Reopen::Tray));
    assert_eq!(
        *w.installer.caught_up.lock().unwrap(),
        [(kept, RUNNING.to_owned(), Reopen::Tray)]
    );
    assert_eq!(
        fs::read_to_string(w.updates.join(CAUGHT_UP_FILE)).unwrap(),
        RUNNING
    );
    // The setup failed: the copy is still swapped, and nothing runs again.
    let later = w.restarted();
    assert!(!later.behind_its_setup() && !later.catch_up(Reopen::Window));
    assert!(!later.keep_own_setup(&setup_of(RUNNING)));
    assert_eq!(w.installer.caught_up.lock().unwrap().len(), 1);
}

#[test]
fn test_the_kept_setup_outlives_the_clean_up_until_it_has_run() {
    let w = swapped();
    let next = next_start(&w);
    next.clean_up_now();
    assert!(w.updates.join(RUNNING).join(SETUP_KEPT).is_file());
    assert!(w.install.keep_own_setup(&setup_of(RUNNING)));
    assert_eq!(w.downloader.calls().len(), 1, "not downloaded twice");
    assert!(next.catch_up(Reopen::Window));
    *w.installer.swapped.lock().unwrap() = false; // the setup wrote its mark
    w.restarted().clean_up_now();
    assert!(!w.updates.join(RUNNING).exists());
}

#[test]
fn test_only_a_swapped_installed_copy_of_the_latest_version_catches_up() {
    let own = setup_of(RUNNING);
    let w = swapped();
    for other in ["0.16.0", "0.17.0"] {
        assert!(!w.install.keep_own_setup(&setup_of(other)), "{other}");
    }
    let unsigned = Release {
        signature_url: None,
        ..own.clone()
    };
    assert!(!w.install.keep_own_setup(&unsigned));
    *w.installer.swapped.lock().unwrap() = false;
    assert!(!w.install.keep_own_setup(&own), "its setup ran");
    *w.installer.swapped.lock().unwrap() = true;
    *w.installer.build.lock().unwrap() = Build::Portable;
    assert!(!w.install.keep_own_setup(&own), "a portable copy");
    *w.installer.build.lock().unwrap() = Build::Setup;
    *w.installer.app.lock().unwrap() = None;
    assert!(!w.install.keep_own_setup(&own), "a build from source");
    assert!(w.downloader.calls().is_empty());
}

#[test]
fn test_a_newer_version_ready_to_install_goes_first() {
    let w = swapped();
    assert!(w.install.keep_own_setup(&setup_of(RUNNING)));
    let newer = w.updates.join("0.17.0");
    fs::create_dir_all(&newer).unwrap();
    fake_prepared(&newer.join(SETUP_KEPT), b"MZ setup").unwrap();
    let next = w.restarted();
    assert_eq!(next.state().phase, InstallPhase::Ready);
    assert!(!next.catch_up(Reopen::Window));
}

#[test]
fn test_a_setup_that_fails_to_download_prove_or_start_is_logged() {
    let w = swapped();
    let offline = UpdateError::new(UpdateProblem::Unreachable, "offline");
    w.downloader.set_outcome(Outcome::Fail(offline));
    let (kept, logs) = logs_at(Level::WARN, || w.install.keep_own_setup(&setup_of(RUNNING)));
    assert!(!kept && logs.contains("offline"), "{logs}");
    w.downloader.set_outcome(Outcome::Finish);

    let next = next_start(&w);
    fs::write(w.updates.join(RUNNING).join(SETUP_KEPT), b"MZ changed").unwrap();
    assert!(!next.catch_up(Reopen::Window), "changed since it was kept");
    assert!(!w.updates.join(RUNNING).exists() && next.behind_its_setup());

    let next = next_start(&w);
    *w.installer.error.lock().unwrap() = Some(UpdateError::new(UpdateProblem::Start, "blocked"));
    let (ran, logs) = logs_at(Level::WARN, || next.catch_up(Reopen::Window));
    assert!(!ran && logs.contains("blocked"), "{logs}");
    assert!(!next.behind_its_setup(), "tried once");
}

#[test]
fn test_without_a_record_of_what_was_tried_no_setup_runs() {
    let w = swapped();
    let next = next_start(&w);
    // A folder in its place can be neither read nor written.
    fs::create_dir(w.updates.join(CAUGHT_UP_FILE)).unwrap();
    let (ran, logs) = logs_at(Level::WARN, || next.catch_up(Reopen::Window));
    assert!(!ran && logs.contains("so none is run"), "{logs}");
    assert!(w.installer.caught_up.lock().unwrap().is_empty());
}
