/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:29.675044
+ Revised: 	2026/12/20 15:58:29.675044
*/

//! "Save diagnostics": where to, in the system's own dialog, and the zip built in the background, as it reads the
//! database and the logs.

use super::System;
use bounty_board_check::diagnostics::DiagnosticsError;
use bounty_board_core::failures::os_failure_text;
use bounty_board_i18n::{t, t_with};
use bounty_board_settings::choices::diagnostics_name;
use bounty_board_ui_shared::{
    background::{self, Failures, Job, JobError},
    messages, pick,
};
use gpui::Context;
use jiff::tz::TimeZone;
use std::{error::Error, io, path::PathBuf, sync::Arc};

const DIAGNOSTICS_THREAD: &str = "bounty-board-diagnostics";

impl System {
    /// Ask where to save the zip; nothing happens when the user cancels.
    pub fn ask_where_to_save(&mut self, cx: &mut Context<Self>) {
        let now = TimeZone::system().to_datetime(self.services.clock.now());
        pick::save_file(&diagnostics_name(now), cx, Self::save_diagnostics);
    }

    /// Write the zip at `target`, the button dimmed meanwhile.
    pub fn save_diagnostics(&mut self, target: PathBuf, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        self.saving = true;
        cx.notify();
        let data = Arc::clone(&self.services.data);
        let shown = target.display().to_string();
        background::run(
            Job::new(DIAGNOSTICS_THREAD)
                .label(format!("saving the diagnostics to {shown}"))
                .failures(Failures::Bugs),
            cx,
            move || data.save_diagnostics(&target),
            move |system, saved, cx| {
                system.saving = false;
                cx.notify();
                let told = match saved {
                    Ok(()) => Ok(t_with(
                        "settings.system.diagnostics_saved",
                        &[("path", &shown)],
                    )),
                    Err(failed) => Err(why(&failed)),
                };
                messages::outcome(told, cx);
            },
        );
    }
}

/// Why the zip wasn't written: what Windows refused, or else that the app itself failed.
fn why(failed: &JobError<DiagnosticsError>) -> String {
    let refused = match failed {
        JobError::Expected(error) => by_windows(error),
        JobError::Bug => None,
    };
    let Some(refused) = refused.map(os_failure_text) else {
        return t("failure.bug");
    };
    t_with("settings.system.diagnostics_failed", &[("error", &refused)])
}

/// What Windows said, opening the file or while the zip was written to it.
fn by_windows(error: &DiagnosticsError) -> Option<&io::Error> {
    match error {
        DiagnosticsError::Io(error) => Some(error),
        _ => error.source()?.downcast_ref(),
    }
}
