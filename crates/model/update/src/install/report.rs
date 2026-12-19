/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.249840
+ Revised: 	2026/12/16 00:37:09.271480
*/

//! Telling the window where the install stands: the state, its changes in the log, and the listeners.

use super::{InstallPhase, InstallState, TARGET, UpdateInstall, locked};
use crate::{
    feeds::panic_text,
    ports::{UpdateError, UpdateProblem},
};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
};

impl UpdateInstall {
    pub(super) fn progress(&self) -> impl FnMut(u64, Option<u64>) + use<> {
        let this = self.clone();
        move |done, total| {
            let mut state = locked(&this.0.state);
            let before = state.clone();
            state.done = done;
            state.total = total;
            let moved = if total.is_some_and(|total| total > 0) {
                state.percent() != before.percent()
            } else {
                state.megabytes() != before.megabytes()
            };
            drop(state);
            if moved || done == 0 {
                this.notify();
            }
        }
    }

    pub(super) fn fail(
        &self,
        version: &str,
        error: &UpdateError,
        path: Option<PathBuf>,
    ) -> InstallState {
        if error.problem == UpdateProblem::Cancelled {
            tracing::info!(target: TARGET, "preparing version {version} failed: {error}");
        } else {
            tracing::warn!(target: TARGET, "preparing version {version} failed: {error}");
        }
        let mut failed = InstallState::new(InstallPhase::Failed, version);
        failed.path = path;
        failed.problem = Some(error.problem);
        self.set(failed)
    }

    pub(super) fn set(&self, state: InstallState) -> InstallState {
        let mut current = locked(&self.0.state);
        if (state.phase, &state.version) != (current.phase, &current.version) {
            tracing::info!(target: TARGET, "update {}: {}", state.version, state.phase.name());
        }
        *current = state.clone();
        drop(current);
        self.notify();
        state
    }

    pub(super) fn notify(&self) {
        let listeners = locked(&self.0.listeners).clone();
        for listener in listeners {
            if let Err(payload) = catch_unwind(AssertUnwindSafe(|| listener())) {
                tracing::error!(target: TARGET, "update listener failed: {}", panic_text(payload.as_ref()));
            }
        }
    }
}
