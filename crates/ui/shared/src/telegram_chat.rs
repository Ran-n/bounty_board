/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.078932
+ Revised: 	2026/12/20 13:05:19.239744
*/

//! Finding a Telegram chat's ID: the chat of the last message sent to the app's bot goes into the field, as if typed,
//! and is saved. For your own chat (Settings) and each player's (Players).

use crate::{
    background::{self, Job, JobError},
    controls::Button,
    fields::{Outcome, SavingField},
    messages,
};
use bounty_board_alerts::NotifyError;
use bounty_board_i18n::{t, t_with};
use gpui::{App, Context, Entity, SharedString};

const DETECT_THREAD: &str = "bounty-board-telegram-detect";

/// Asks Telegram for one field. The field is an entity, so it is the one on screen however long the answer takes.
#[derive(Default)]
pub struct ChatDetector {
    asking: bool,
}

impl ChatDetector {
    pub fn is_asking(&self) -> bool {
        self.asking
    }

    /// The button, dimmed while Telegram answers; its view adds the words, the hint and the click.
    pub fn button(&self, id: impl Into<SharedString>, label: impl Into<SharedString>) -> Button {
        Button::new(id, label).busy(self.asking)
    }

    /// Ask `find` (`NotificationSetup::find_telegram_chat`) and put the answer in `field`.
    pub fn detect(
        &mut self,
        find: impl FnOnce() -> Result<String, NotifyError> + Send + 'static,
        field: &Entity<SavingField>,
        cx: &mut Context<Self>,
    ) {
        if self.asking {
            return;
        }
        self.asking = true;
        cx.notify();
        let field = field.downgrade();
        background::run(
            Job::new(DETECT_THREAD),
            cx,
            find,
            move |detector, found, cx| {
                detector.asking = false;
                cx.notify();
                let found = match found {
                    Ok(found) => found,
                    Err(error) => return messages::error(failure_text(&error), cx),
                };
                if found.is_empty() {
                    return messages::error(t("settings.channels.no_messages"), cx);
                }
                let filled = field.update(cx, |field, cx| field.fill_then(&found, say_saved, cx));
                if let Err(error) = filled {
                    tracing::info!(target: "bounty_board::window", "a chat was found for a field that is gone: {error:#}");
                }
            },
        );
    }
}

/// The chat found was saved, or the field says why not.
fn say_saved(outcome: &Outcome, cx: &mut App) {
    if matches!(outcome, Outcome::Saved) {
        messages::show(t("settings.channels.chat_found"), cx);
    }
}

/// The notifier's error is in words already; the details are logged by it.
fn failure_text(error: &JobError<NotifyError>) -> String {
    error.text(|error| {
        t_with(
            "settings.channels.telegram_unreachable",
            &[("error", error)],
        )
    })
}
