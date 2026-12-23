/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:41.282915
+ Revised: 	2026/12/20 15:58:41.282915
*/

//! The language picker and the themes (`test_language.py`, `test_views.py`, `test_ui_fixes.py`).

use super::{
    made_up::World,
    shown::{act, show},
};
use crate::sections::appearance::{SYSTEM_KEY, languages};
use bounty_board_i18n::{FLAGS, LANGUAGES, SYSTEM};
use bounty_board_settings::AlertSwitch;
use bounty_board_ui_shared::{controls::Mark, flags::flag};
use gpui::TestAppContext;

#[gpui::test]
fn test_language_picker_saves_the_choice_and_system_again(cx: &mut TestAppContext) {
    let listed = languages("gl");
    let first = (listed[0].key.as_ref(), listed[0].text.as_ref());
    assert_eq!(first, (SYSTEM_KEY, "System (Galego)"));
    let codes: Vec<&str> = listed[1..].iter().map(|one| one.key.as_ref()).collect();
    assert_eq!(codes, LANGUAGES.map(|(code, _)| code));
    let mut shown = show(World::new(), cx);
    assert_eq!(shown.told()["language"], SYSTEM_KEY);
    act!(shown, appearance, |section, cx| section
        .pick_language("fr", cx));
    assert_eq!(shown.world.current().language, "fr");
    assert_eq!(shown.told()["language"], "fr");
    act!(shown, appearance, |section, cx| section
        .pick_language(SYSTEM_KEY, cx));
    assert_eq!(shown.world.current().language, SYSTEM);
}

#[test]
fn test_language_picker_shows_each_language_flag() {
    let flag_of = |code: &str| {
        let found = FLAGS.iter().find(|(of, _)| *of == code);
        found.expect("a flag for every language").1
    };
    let shown: Vec<_> = languages("gl").into_iter().map(|one| one.mark).collect();
    let expected = std::iter::once("gl").chain(LANGUAGES.map(|(code, _)| code));
    let expected: Vec<_> = expected
        .map(|code| Some(Mark::Flag(flag_of(code).into())))
        .collect();
    assert_eq!(shown, expected);
    assert!(flag(flag_of("gl")).is_some() && flag(flag_of("ja")) == flag("jp"));
}

#[gpui::test]
fn test_the_language_picker_goes_back_when_it_cannot_be_saved(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.refuse_saves();
    act!(shown, appearance, |section, cx| section
        .pick_language("de", cx));
    assert_eq!(shown.told()["language"], SYSTEM_KEY);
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
