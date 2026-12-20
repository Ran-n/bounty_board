/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.657996
+ Revised: 	2026/12/20 02:48:14.657996
*/

//! The ported cases of `tests/ui/test_ui_fixes.py` about changing a setting from a control with no field.

use super::{REFUSED, locked, told, window};
use crate::{
    messages::Kind,
    settings::{self, Saved},
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::{SettingsRepository, testing::FakeSettings};
use gpui::TestAppContext;
use tracing::Level;

/// A switch draws the setting itself, so a refused change leaves it as it was.
#[gpui::test]
fn regression_a_switch_that_cannot_be_saved_flips_back_and_says_why(cx: &mut TestAppContext) {
    window(cx);
    let settings = locked();
    let saved = cx.update(|cx| settings::save(&*settings, |all| all.toast_enabled = true, cx));
    assert_eq!(saved, Saved::No);
    assert!(!settings.current().toast_enabled, "what the switch draws");
    assert!(told(cx)[0].1.starts_with(REFUSED));
}

#[gpui::test]
fn regression_save_settings_tells_the_user_and_reports_failure(cx: &mut TestAppContext) {
    window(cx);
    let (saved, log) = logs_at(Level::ERROR, || {
        cx.update(|cx| settings::save(&*locked(), |_| (), cx))
    });
    assert_eq!(saved, Saved::No);
    assert!(log.contains("could not save the settings"), "{log}");
    let messages = told(cx);
    assert!(messages[0].0 == Kind::Failure && messages[0].1.starts_with(REFUSED));
}

#[gpui::test]
fn test_save_settings_succeeds_quietly(cx: &mut TestAppContext) {
    window(cx);
    let settings = FakeSettings::default();
    let saved = cx.update(|cx| settings::save(&settings, |all| all.debug_log = true, cx));
    assert_eq!((saved, told(cx)), (Saved::Yes, vec![]));
    assert!(settings.current().debug_log);
}

/// A control with no place for words says it as a message, and the failure is a line of the log.
#[gpui::test]
fn test_a_failed_save_without_a_restore_still_says_so(cx: &mut TestAppContext) {
    window(cx);
    let (_, log) = logs_at(Level::WARN, || {
        cx.update(|cx| settings::save(&*locked(), |_| (), cx))
    });
    let words = &told(cx)[0].1;
    assert!(
        log.contains("WARN") && log.contains(words.as_str()),
        "{log}"
    );
}

/// The form for a control that shows the refusal itself gives it back and opens no message.
#[gpui::test]
fn test_a_failed_save_restores_the_control_and_says_nothing_when_it_is_off_the_page(
    cx: &mut TestAppContext,
) {
    window(cx);
    let settings = locked();
    let refused = settings::update(&*settings, |all| all.toast_enabled = true);
    assert!(refused.is_err() && !settings.current().toast_enabled);
    assert_eq!(told(cx), []);
}
