/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.163728
+ Revised: 	2026/12/16 00:14:08.687739
*/

//! The download's own thread: starting it, waiting for it, and stopping it at shutdown.

use super::{DOWNLOAD_THREAD, InstallPhase, InstallState, TARGET, UpdateInstall, locked};
use crate::{
    feeds::panic_text,
    ports::{UpdateError, UpdateProblem},
    release::Release,
};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    time::{Duration, Instant},
};

impl UpdateInstall {
    /// Prepares `release` on a thread of its own; `false` when one is already being prepared.
    pub fn install(&self, release: &Release) -> bool {
        let _one = locked(&self.0.starting);
        if self.state().busy() {
            tracing::info!(target: TARGET, "install of {} asked while one is running: ignored", release.version);
            return false;
        }
        self.set(InstallState::new(
            InstallPhase::CheckingFolder,
            release.version.to_string(),
        ));
        let (this, release) = (self.clone(), release.clone());
        let started = self.start(
            DOWNLOAD_THREAD,
            Box::new(move || this.prepare_safely(&release)),
        );
        match started {
            Ok(handle) => *locked(&self.0.thread) = Some(handle),
            Err(error) => self.not_started(&error),
        }
        true
    }

    /// The download's thread couldn't be started: a failure the user can retry.
    fn not_started(&self, error: &std::io::Error) {
        let failure = UpdateError::new(UpdateProblem::Unexpected, error.to_string());
        self.fail(&self.state().version, &failure, None);
    }

    /// The download thread, while there is one: its name, and whether it is still running.
    pub fn download_thread(&self) -> Option<(String, bool)> {
        locked(&self.0.thread).as_ref().map(|handle| {
            let name = handle.thread().name().unwrap_or_default().to_owned();
            (name, !handle.is_finished())
        })
    }

    /// Waits for the download thread to end (tests, and the shutdown through [`stop`](Self::stop)).
    pub fn join(&self) {
        if let Some(handle) = locked(&self.0.thread).take() {
            joined(handle);
        }
    }

    /// [`prepare`](Self::prepare) on the download thread: a bug ends it as a failure the user can retry, never
    /// stuck busy.
    fn prepare_safely(&self, release: &Release) {
        let version = release.version.to_string();
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| self.prepare(release))) {
            let why = panic_text(payload.as_ref());
            tracing::error!(target: TARGET, "preparing version {version} stopped on an unexpected error: {why}");
            self.fail(
                &version,
                &UpdateError::new(UpdateProblem::Unexpected, why),
                None,
            );
        }
    }

    /// The app is shutting down: a download stops (and deletes its partial file).
    pub fn stop(&self) {
        self.0.stop.set();
        let wait = *locked(&self.0.stop_wait);
        let mut thread = locked(&self.0.thread);
        let Some(handle) = thread.as_ref() else {
            return;
        };
        let started = Instant::now();
        while !handle.is_finished() && started.elapsed() < wait {
            std::thread::sleep(Duration::from_millis(5));
        }
        if !handle.is_finished() {
            tracing::error!(target: TARGET, "the update download did not stop within {} s", wait.as_secs());
            return;
        }
        if let Some(handle) = thread.take() {
            joined(handle);
        }
    }
}

/// Waits for the download thread, which never ends on a panic (`prepare_safely` catches it): one that did is logged.
fn joined(handle: std::thread::JoinHandle<()>) {
    if handle.join().is_err() {
        tracing::error!(target: TARGET, "the update download thread ended on a panic");
    }
}
