/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:18.081703
+ Revised: 	2026/12/20 15:59:18.081703
*/

//! The store events' section (`test_stores.py`, `test_remembered_open_state.py`,
//! `test_save_failures_and_log_privacy.py`).

use super::{
    made_up::{Answers, World, locked},
    shown::{Shown, act, show},
};
use crate::sections::stores::km;
use bounty_board_core::log_capture::logs_at;
use bounty_board_i18n::{Translator, t_with};
use bounty_board_settings::AlertSwitch;
use bounty_board_ui_shared::fields::SavingField;
use gpui::{Entity, TestAppContext};
use serde_json::json;
use tracing::Level;

/// The fields' places in the section.
const SEARCH: usize = 0;
const ALERT: usize = 1;
const REMIND: usize = 2;

fn field(shown: &mut Shown, at: usize) -> Entity<SavingField> {
    act!(shown, stores, |stores, _cx| stores.numbers()[at]
        .field()
        .clone())
}

fn type_in(shown: &mut Shown, at: usize, text: &str) -> Option<String> {
    let field = field(shown, at);
    shown.type_in(&field, text);
    shown.error_of(&field)
}

/// Favourites already picked.
fn with_favourites(favourites: &[i64]) -> World {
    let world = World::new();
    world.change(|settings| settings.stores.favourite_stores = favourites.to_vec());
    world
}

#[gpui::test]
fn test_settings_section_saves_radii_and_lists_favourites(cx: &mut TestAppContext) {
    let mut shown = show(with_favourites(&[7]), cx);
    let error = type_in(&mut shown, SEARCH, "501");
    assert_eq!(error.as_deref(), Some("Enter a whole number from 1 to 500"));
    assert_eq!(shown.world.current().stores.radius_km, 25);
    for (typed, saved) in [("60", 60), ("10", 10)] {
        assert_eq!(type_in(&mut shown, SEARCH, typed), None);
        assert_eq!(shown.world.current().stores.radius_km, saved);
    }
    assert_eq!(type_in(&mut shown, ALERT, "0"), None);
    assert_eq!(shown.world.current().stores.alert_radius_km, 0);
    assert_eq!(type_in(&mut shown, REMIND, "3"), None);
    assert_eq!(shown.world.current().stores.remind_days_before, 3);
    shown.until("the store's name", |told| {
        told["favourites"] == json!(["Hobby Port"])
    });
    act!(shown, stores, |stores, cx| stores.remove_favourite(7, cx));
    assert!(shown.world.current().stores.favourite_stores.is_empty());
    assert_eq!(shown.told()["favourites"], json!([]), "None yet is said");
}

#[gpui::test]
fn test_a_new_radius_in_settings_is_the_stores_tabs_again(cx: &mut TestAppContext) {
    let world = World::new();
    world.change(|settings| settings.view.stores.radius_km = Some(150));
    let mut shown = show(world, cx);
    type_in(&mut shown, SEARCH, "40");
    let current = shown.world.current();
    let radii = (current.stores.radius_km, current.view.stores.radius_km);
    assert_eq!(radii, (40, None));
}

#[gpui::test]
fn test_settings_switches_save(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    act!(shown, stores, |stores, cx| stores.switch(&false, cx));
    assert!(!shown.world.current().stores.enabled);
    let new = AlertSwitch::NewStoreEvents;
    act!(shown, alerts, |alerts, cx| alerts.switch(new, &false, cx));
    assert!(!shown.world.current().alerts.new_store_events);
}

/// Python's fields said "km" in every language. The unit is the catalog's, and a field without one shows none.
#[test]
fn test_the_store_radius_fields_use_the_catalog_unit() {
    bounty_board_i18n::choose("en");
    let unit = |text: String| text.trim().to_owned();
    assert_eq!(unit(t_with("unit.km", &[("value", &"")])), km());
    let translator = Translator::bundled();
    for (code, _) in bounty_board_i18n::LANGUAGES {
        translator.choose(code);
        assert_eq!(
            unit(translator.t("unit.km", &[("value", &"")])),
            "km",
            "{code}"
        );
    }
}

#[gpui::test]
fn test_settings_remove_favourite_works(cx: &mut TestAppContext) {
    let shown = show(with_favourites(&[7]), cx);
    act!(shown, stores, |stores, cx| stores.remove_favourite(7, cx));
    assert!(shown.world.current().stores.favourite_stores.is_empty());
}

#[gpui::test]
fn test_settings_remove_favourite_failure_is_shown_and_keeps_the_chip(cx: &mut TestAppContext) {
    let mut shown = show(with_favourites(&[7]), cx);
    shown.world.refuse_saves();
    let ((), log) = logs_at(Level::ERROR, || {
        act!(shown, stores, |stores, cx| stores.remove_favourite(7, cx));
    });
    shown.failure();
    assert_eq!(shown.world.current().stores.favourite_stores, [7]);
    assert_eq!(log.lines().count(), 1, "{log}");
    assert!(log.contains("toggling favourite store 7 failed"), "{log}");
}

/// A store without a name, or not known any more, goes by its ID; the chips are there before the names.
#[gpui::test]
fn unit_a_favourite_without_a_name_goes_by_its_id(cx: &mut TestAppContext) {
    let world = with_favourites(&[7, 31, 99]);
    world.model.answer(Answers::Held);
    let mut shown = super::shown::open(world, cx);
    let before = json!(["Store 7", "Store 31", "Store 99"]);
    assert_eq!(shown.told()["favourites"], before);
    shown.world.model.answer(Answers::AtOnce);
    shown.until("the names", |told| {
        told["favourites"] == json!(["Hobby Port", "Store 31", "Store 99"])
    });
}

#[gpui::test]
fn unit_without_favourites_no_names_are_read(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    assert_eq!(*locked(&shown.world.model.names_read), 0);
}
