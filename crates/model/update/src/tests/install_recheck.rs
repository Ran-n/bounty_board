/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:52:38.453432
+ Revised: 	2026/12/22 20:51:24.127195
*/

//! A prepared program is proven again before it is offered at a later start and before it replaces the app: one
//! that changed or has no proof beside it is deleted, never run.

use super::install_world::{installs, prepared};
use crate::{
    install::{InstallPhase, UpdateInstall},
    names::EXECUTABLE,
    ports::UpdateProblem,
    testing::{FakeUpdateInstaller, release},
};
use bounty_board_core::log_capture::logs_at;
use std::{fs, sync::Arc};
use tracing::Level;

#[test]
fn regression_a_tampered_prepared_program_is_never_offered_and_is_deleted() {
    let w = installs();
    prepared(&w.updates, "9.9.9");
    fs::write(
        w.updates.join("9.9.9").join(EXECUTABLE),
        b"MZ changed on disk",
    )
    .unwrap();
    let (install, logs) = logs_at(Level::WARN, || w.restarted());
    assert_eq!(install.state().phase, InstallPhase::Idle);
    assert!(!w.updates.join("9.9.9").exists());
    assert!(
        logs.contains("the prepared version 9.9.9 failed its check again"),
        "{logs}"
    );
}

#[test]
fn regression_an_unsigned_prepared_program_is_never_offered() {
    let w = installs();
    let folder = w.updates.join("9.9.9");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(EXECUTABLE), b"MZ from a debug run").unwrap();
    assert_eq!(w.restarted().state().phase, InstallPhase::Idle);
    assert!(!folder.exists());
}

#[test]
fn test_a_bad_newest_prepared_version_gives_way_to_an_older_good_one() {
    let w = installs();
    prepared(&w.updates, "0.17.0");
    prepared(&w.updates, "0.18.0");
    fs::write(w.updates.join("0.18.0").join(EXECUTABLE), b"MZ bad").unwrap();
    let state = w.restarted().state();
    assert_eq!(
        (state.phase, state.version.as_str()),
        (InstallPhase::Ready, "0.17.0")
    );
}

#[test]
fn regression_every_older_prepared_version_is_deleted_once_a_newer_one_proves() {
    let w = installs();
    for version in ["0.17.0", "0.18.0", "0.19.0"] {
        prepared(&w.updates, version);
    }
    let (install, logs) = logs_at(Level::INFO, || w.restarted());
    let state = install.state();
    assert_eq!(
        (state.phase, state.version.as_str()),
        (InstallPhase::Ready, "0.19.0")
    );
    assert!(w.updates.join("0.19.0").join(EXECUTABLE).is_file());
    for older in ["0.17.0", "0.18.0"] {
        assert!(!w.updates.join(older).exists(), "{older} is swept too");
        assert!(
            logs.contains(&format!(
                "deleted the prepared version {older}: a newer one is ready"
            )),
            "{logs}"
        );
    }
}

#[cfg(windows)]
#[test]
fn test_an_older_prepared_version_that_wont_delete_is_logged_and_left_for_the_next_start() {
    let w = installs();
    prepared(&w.updates, "0.17.0");
    prepared(&w.updates, "0.18.0");
    let held = super::install_world::refusals::held(&w.updates.join("0.17.0").join(EXECUTABLE));
    let (install, logs) = logs_at(Level::WARN, || w.restarted());
    drop(held);
    assert_eq!(
        install.state().version,
        "0.18.0",
        "the newer one is still offered"
    );
    assert!(
        logs.contains("could not delete") && logs.contains("tried again at the next start"),
        "{logs}"
    );
    assert!(w.updates.join("0.17.0").exists());
}

#[test]
fn regression_a_program_changed_after_it_was_ready_is_refused_at_restart() {
    let w = installs();
    w.install.prepare(&release("0.17.0"));
    let program = w.install.state().path.unwrap();
    fs::write(&program, b"MZ swapped behind the app's back").unwrap();
    let mut quit = false;
    assert!(!w.install.restart(&mut || {
        quit = true;
        true
    }));
    assert!(
        !quit && w.installer.started().is_empty(),
        "nothing started, the app keeps running"
    );
    let state = w.install.state();
    assert_eq!(
        (state.phase, state.problem),
        (InstallPhase::Failed, Some(UpdateProblem::Damaged))
    );
    assert!(!program.exists());
}

#[test]
fn test_a_downloader_that_keeps_no_proof_refuses_every_prepared_program() {
    // The port's default: nothing is trusted that can't be checked.
    struct NoProof;
    impl crate::ports::UpdateDownloader for NoProof {
        fn download(
            &self,
            _: &crate::release::Release,
            _: &std::path::Path,
            _: crate::ports::Watch<'_>,
        ) -> Result<std::path::PathBuf, crate::ports::UpdateError> {
            unreachable!("not downloaded")
        }
    }
    let w = installs();
    prepared(&w.updates, "0.17.0");
    let install = UpdateInstall::new(
        Arc::new(NoProof),
        Arc::new(FakeUpdateInstaller::new(Some(w.app.clone()))),
        &w.updates,
        "0.16.1",
    );
    assert_eq!(install.state().phase, InstallPhase::Idle);
}
