/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:50:39.143925
+ Revised: 	2026/12/22 20:18:03.530962
*/

//! Cancel: the download under way stops and leaves nothing behind, the install goes back to nothing prepared, and
//! the next Install runs unstopped (each download watches a stop of its own).

use super::install_world::installs;
use crate::{
    install::{InstallPhase, InstallState, UpdateInstall},
    names::EXECUTABLE,
    ports::{UpdateDownloader, UpdateError, UpdateProblem, Watch},
    release::Release,
    testing::{Gate, Outcome, fake_prepared, release},
};
use bounty_board_core::log_capture::logs_at;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tracing::Level;

#[test]
fn regression_cancel_mid_download_leaves_no_file_and_a_new_install_works() {
    let w = installs();
    let gate = Gate::default();
    *w.downloader.hold.lock().unwrap() = Some(gate.clone());
    assert!(w.install.install(&release("0.17.0")));
    let (cancelled, logs) = logs_at(Level::INFO, || w.install.cancel());
    assert!(cancelled);
    assert!(
        logs.contains("the download of 0.17.0 is cancelled"),
        "{logs}"
    );
    gate.open();
    w.install.join();
    assert_eq!(
        w.install.state(),
        InstallState::default(),
        "back to Install, no failure shown"
    );
    assert!(!w.updates.join("0.17.0").join(EXECUTABLE).exists());
    *w.downloader.hold.lock().unwrap() = None;
    assert!(w.install.install(&release("0.17.0")));
    w.install.join();
    assert_eq!(
        w.install.state().phase,
        InstallPhase::Ready,
        "the next download is not stopped"
    );
}

#[test]
fn test_cancel_with_no_download_under_way_does_nothing() {
    let w = installs();
    assert!(!w.install.cancel());
    w.install.prepare(&release("0.17.0"));
    assert!(!w.install.cancel());
    assert_eq!(w.install.state().phase, InstallPhase::Ready);
}

/// Downloads the program, then has Cancel pressed before it returns (a Cancel during the last check).
#[derive(Default)]
struct CancelledAtTheEnd(Mutex<Option<UpdateInstall>>);

impl UpdateDownloader for CancelledAtTheEnd {
    fn download(
        &self,
        _release: &Release,
        target_dir: &Path,
        _watch: Watch<'_>,
    ) -> Result<PathBuf, UpdateError> {
        let program = target_dir.join(EXECUTABLE);
        std::fs::create_dir_all(target_dir).unwrap();
        std::fs::write(&program, b"MZ new").unwrap();
        let install = self.0.lock().unwrap().clone().expect("the install");
        assert!(install.cancel());
        Ok(program)
    }
}

#[test]
fn regression_a_download_cancelled_during_its_last_check_is_not_kept() {
    let w = installs();
    let downloader = Arc::new(CancelledAtTheEnd::default());
    let install = UpdateInstall::new(
        downloader.clone(),
        w.installer.clone(),
        &w.updates,
        "0.16.1",
    );
    *downloader.0.lock().unwrap() = Some(install.clone());
    let state = install.prepare(&release("0.17.0"));
    assert_eq!(state, InstallState::default());
    assert!(
        !w.updates.join("0.17.0").exists(),
        "the program it kept is deleted"
    );
}

#[test]
fn test_a_stop_at_shutdown_is_still_a_quiet_failure_not_a_cancel() {
    let w = installs();
    w.downloader.set_outcome(Outcome::Fail(UpdateError::new(
        UpdateProblem::Cancelled,
        "stopped",
    )));
    let state = w.install.prepare(&release("0.17.0"));
    assert_eq!(
        (state.phase, state.problem),
        (InstallPhase::Failed, Some(UpdateProblem::Cancelled))
    );
}

/// Downloads and checks the program, then has the app shut down before it returns (a quit during the last chunk).
#[derive(Default)]
struct ShutDownAtTheEnd(Mutex<Option<UpdateInstall>>);

impl UpdateDownloader for ShutDownAtTheEnd {
    fn download(
        &self,
        _release: &Release,
        target_dir: &Path,
        watch: Watch<'_>,
    ) -> Result<PathBuf, UpdateError> {
        let program = target_dir.join(EXECUTABLE);
        std::fs::create_dir_all(target_dir).unwrap();
        fake_prepared(&program, b"MZ new").unwrap();
        let install = self.0.lock().unwrap().clone().expect("the install");
        install.stop();
        assert!(watch.stop.is_set(), "the shutdown stops the download too");
        Ok(program)
    }

    fn recheck(&self, version: &str, program: &Path) -> Result<(), UpdateError> {
        crate::testing::FakeUpdateDownloader::default().recheck(version, program)
    }
}

#[test]
fn regression_a_shutdown_after_the_last_chunk_keeps_the_checked_build_for_the_next_start() {
    let w = installs();
    let downloader = Arc::new(ShutDownAtTheEnd::default());
    let install = UpdateInstall::new(
        downloader.clone(),
        w.installer.clone(),
        &w.updates,
        "0.16.1",
    );
    *downloader.0.lock().unwrap() = Some(install.clone());
    let state = install.prepare(&release("0.17.0"));
    assert_eq!(
        (state.phase, state.problem),
        (InstallPhase::Ready, None),
        "not \"the app is closing\""
    );
    let program = w.updates.join("0.17.0").join(EXECUTABLE);
    assert!(program.is_file(), "the finished build is kept");
    let next = UpdateInstall::new(downloader, w.installer.clone(), &w.updates, "0.16.1").state();
    assert_eq!(
        (next.phase, next.path),
        (InstallPhase::Ready, Some(program)),
        "the next start offers Restart to update"
    );
}
