/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:41.282915
+ Revised: 	2026/12/27 12:16:11.602790
*/

//! The language picker and the themes (`test_language.py`, `test_views.py`, `test_ui_fixes.py`).

use super::{
    made_up::World,
    shown::{act, show},
};
use bounty_board_settings::AlertSwitch;
use bounty_board_ui_shared::languages::pick;
use gpui::TestAppContext;

/// Picked in Settings, a language is saved and stays the app's; a save that is refused is told.
#[gpui::test]
fn test_a_language_picked_is_saved_or_the_refusal_told(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let settings = shown.world.services().settings;
    shown.cx.update(|_, cx| pick(&*settings, "fr", cx));
    assert_eq!(shown.world.current().language, "fr");
    shown.world.refuse_saves();
    shown.cx.update(|_, cx| pick(&*settings, "de", cx));
    assert_eq!(shown.world.current().language, "fr");
    assert!(shown.failure().starts_with("Could not save the setting:"));
}

#[gpui::test]
fn test_settings_theme_swatch_and_switch_save(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    act!(shown, appearance, |section, cx| section
        .pick_theme("nord", cx));
    assert_eq!(shown.world.current().theme, "nord");
    let reminders = AlertSwitch::Reminders;
    let label = bounty_board_i18n::t(&format!("settings.alerts.{}", reminders.name()));
    assert_eq!(label, "Reminder before a tournament");
    act!(shown, alerts, |section, cx| section
        .switch(reminders, &false, cx));
    assert!(!shown.world.current().alerts.reminders);
}

#[gpui::test]
fn unit_a_theme_that_cannot_be_saved_is_told(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.refuse_saves();
    act!(shown, appearance, |section, cx| section
        .pick_theme("nord", cx));
    assert!(shown.failure().starts_with("Could not save the setting:"));
    assert_eq!(shown.world.current().theme, "gruvbox");
}
