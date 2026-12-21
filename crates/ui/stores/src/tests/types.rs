/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:34.134160
+ Revised: 	2026/12/21 05:08:37.396089
*/

//! The type menu: the ported cases of `tests/ui/test_stores.py` about it.

use super::{made_up::mixed, support::Shown};
use bounty_board_core::option_filter::Toggle;
use bounty_board_settings::SettingsRepository;
use gpui::TestAppContext;
use serde_json::{Value, json};

fn rows(shown: &mut Shown<'_>) -> Value {
    shown.told()["filters"]["types"]["rows"].take()
}

fn button(shown: &mut Shown<'_>) -> String {
    let told = shown.told()["filters"]["types"]["button"].take();
    told.as_str().expect("words").to_owned()
}

fn toggle(shown: &mut Shown<'_>, key: &str) {
    let key = key.to_owned();
    shown.change(move |tab, cx| tab.change(|list| list.types.toggle(Toggle::of(&key)), cx));
}

#[gpui::test]
fn test_type_menu_filters_and_is_remembered(cx: &mut TestAppContext) {
    // Python's first check, one menu and no chips, needs the names drawn: clicked.rs,
    // rendered_type_menu_rows_stay_open_and_are_changed_in_place, makes it on a real window.
    let world = mixed();
    let mut shown = Shown::new(&world, cx);
    let expected = json!([
        ["All", null, "Yes"],
        ["Store Tournament", 1, "Yes"],
        ["Pre-release", 1, "Yes"],
        ["Pirates Party", 1, "Yes"],
    ]);
    assert_eq!(rows(&mut shown), expected);
    assert_eq!(button(&mut shown), "Type: All");
    toggle(&mut shown, "*"); // none picked
    assert_eq!(button(&mut shown), "Type: None");
    assert_eq!(shown.told()["count"], "0 of 3 store events");
    toggle(&mut shown, "Pirates Party");
    let told = shown.told();
    assert_eq!(told["count"], "1 of 3 store events");
    assert_eq!(told["cards"]["2"]["store"], "Hobby Port");
    assert_eq!(button(&mut shown), "Type: Pirates Party");
    let saved = world.settings.current().view.stores.types.clone();
    assert_eq!(saved, Some(vec!["Pirates Party".to_owned()]));
    let mut again = Shown::new(&world, cx);
    assert_eq!(again.told()["count"], "1 of 3 store events");
    assert_eq!(button(&mut again), "Type: Pirates Party");
}

#[gpui::test]
fn test_type_menu_says_how_many_types_are_picked(cx: &mut TestAppContext) {
    let world = mixed();
    let mut shown = Shown::new(&world, cx);
    toggle(&mut shown, "Pre-release");
    assert_eq!(button(&mut shown), "Type: 2 of 3");
    assert_eq!(rows(&mut shown)[0][2], "Partly");
    toggle(&mut shown, "Pre-release"); // every type again: back to "All"
    assert_eq!(button(&mut shown), "Type: All");
    assert_eq!(world.settings.current().view.stores.types, None);
}

#[gpui::test]
fn test_type_menu_counts_follow_the_other_filters(cx: &mut TestAppContext) {
    let world = mixed();
    world.settings(|settings| settings.stores.favourite_stores = vec![30]);
    let mut shown = Shown::new(&world, cx);
    shown.change(|tab, cx| tab.change(|list| list.favourites_only = true, cx));
    let rows = rows(&mut shown);
    let expected = json!([
        ["Store Tournament", 0, "Yes"],
        ["Pre-release", 0, "Yes"],
        ["Pirates Party", 1, "Yes"],
    ]);
    assert_eq!(
        rows.as_array().expect("rows")[1..],
        *expected.as_array().expect("rows")
    );
}
