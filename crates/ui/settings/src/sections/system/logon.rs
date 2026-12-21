/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:31.258690
+ Revised: 	2026/12/20 16:16:03.614357
*/

//! The "Start at logon" switch: its entry is Windows' own, so it is written in the background.

use super::System;
use bounty_board_core::failures::os_failure_text;
use bounty_board_i18n::t_with;
use bounty_board_settings::{StartAtLogonError, Switch};
use bounty_board_ui_shared::{
    background::{self, Failures, Job, JobError},
    messages,
    settings::refusal_text,
};
use gpui::Context;
use std::sync::Arc;

const LOGON_THREAD: &str = "bounty-board-start-at-logon";

impl System {
    /// Turn start at logon on or off. The switch is dimmed meanwhile, and shows what is saved once that is known.
    pub fn start_at_logon(&mut self, on: &bool, cx: &mut Context<Self>) {
        if self.logon.is_some() {
            return;
        }
        let on = *on;
        self.logon = Some(on);
        cx.notify();
        let start_at_logon = Arc::clone(&self.services.start_at_logon);
        background::run(
            Job::new(LOGON_THREAD)
                .label("changing start at logon")
                .failures(Failures::Bugs),
            cx,
            move || start_at_logon.set(Switch::from(on)),
            |system, changed, cx| {
                system.logon = None;
                cx.notify();
                if let Err(failed) = changed {
                    tell(&failed, cx);
                }
            },
        );
    }
}

fn tell(failed: &JobError<StartAtLogonError>, cx: &mut Context<System>) {
    let told = failed.text(|error| match error {
        StartAtLogonError::Os(error) => t_with(
            "settings.system.logon_failed",
            &[("error", &os_failure_text(error))],
        ),
        StartAtLogonError::Settings(refused) => refusal_text(*refused),
    });
    messages::error(told, cx);
}
