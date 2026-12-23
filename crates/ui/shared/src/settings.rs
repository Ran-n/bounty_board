/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.842413
+ Revised: 	2026/12/20 02:48:13.842413
*/

//! Changing a setting from the window. The file is written in the background, so only a refusal comes back here: it
//! was locked at start-up. A write that fails later is told by the shell, from `subscribe_write_failed`.

use crate::messages;
use bounty_board_core::failures::{os_failure_text, unexpected_failure_text};
use bounty_board_i18n::t_with;
use bounty_board_settings::{SaveError, Settings, SettingsLocked, SettingsRepository};
use gpui::App;

const TARGET: &str = "bounty_board::settings";

/// Whether a change was applied; when it wasn't, the control still shows the saved value.
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    Yes,
    No,
}

/// Change a setting, for a control with no place for words: a refusal is shown as a message.
pub fn save(
    settings: &dyn SettingsRepository,
    change: impl FnMut(&mut Settings),
    cx: &mut App,
) -> Saved {
    match update(settings, change) {
        Ok(()) => Saved::Yes,
        Err(refused) => {
            messages::error(refusal_text(refused), cx);
            Saved::No
        }
    }
}

/// Change a setting, for a control that shows the refusal itself ([`refusal_text`] words it).
pub fn update(
    settings: &dyn SettingsRepository,
    mut change: impl FnMut(&mut Settings),
) -> Result<(), SettingsLocked> {
    settings.update(&mut change).map(drop).inspect_err(|error| {
        tracing::error!(target: TARGET, "could not save the settings: {error}");
    })
}

/// A refused change, in words for the user.
pub fn refusal_text(refused: SettingsLocked) -> String {
    t_with("settings.save_error", &[("error", &refused)])
}

/// The settings file could not be written, in words for the user (the details are logged where it happens).
pub fn write_failure_text(error: &SaveError) -> String {
    let reason = match error {
        SaveError::File(error) => os_failure_text(error),
        SaveError::Unexpected(_) => unexpected_failure_text(error),
    };
    t_with("settings.save_error", &[("error", &reason)])
}
