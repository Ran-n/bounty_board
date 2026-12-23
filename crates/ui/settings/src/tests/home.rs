/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:51.687555
+ Revised: 	2026/12/20 15:58:51.687555
*/

//! The home: typed, found, not found, the service down, cleared (`test_settings_sections.py`,
//! `test_background_work.py`, `test_ui_fixes.py`).

use super::{
    made_up::{Answers, World, locked},
    shown::{Shown, act, show},
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_ui_shared::fields::InputEvent;
use gpui::TestAppContext;
use serde_json::{Value, json};
use tracing::Level;

const BUG: &str = "Something went wrong inside the app. The details are in the log.";
const VIGO: &str = "Vigo, Spain";

/// No home yet, and a place that can be found.
fn world() -> World {
    let world = World::new();
    world.model.place(VIGO, (42.24, -8.72));
    world
}

fn type_place(shown: &mut Shown, place: &str) {
    act!(shown, home, |home, cx| {
        let field = home.place().clone();
        field.update(cx, |field, cx| field.set_text(place, cx));
    });
}

/// Type `place` and press Set; what the section says once it was looked up.
fn set(shown: &mut Shown, place: &str) -> Value {
    type_place(shown, place);
    act!(shown, home, |home, cx| home.locate(cx));
    answered(shown)
}

fn answered(shown: &mut Shown) -> Value {
    shown.until("an answer", |told| told["home"]["locating"] == false)["home"].clone()
}

#[gpui::test]
fn test_setting_home_without_a_place_asks_for_one(cx: &mut TestAppContext) {
    let mut shown = show(world(), cx);
    let home = set(&mut shown, "  ");
    assert_eq!(home["error"], "Type a place first");
    assert!(locked(&shown.world.model.asked).is_empty());
}

#[gpui::test]
fn test_a_found_place_becomes_home(cx: &mut TestAppContext) {
    let mut shown = show(world(), cx);
    type_place(&mut shown, " Vigo, Spain ");
    act!(shown, home, |home, cx| {
        let field = home.place().clone();
        field.update(cx, |_, cx| cx.emit(InputEvent::Submitted));
    });
    let home = answered(&mut shown);
    assert_eq!((&home["error"], &home["set"]), (&Value::Null, &json!(true)));
    assert_eq!(home["where"], "Vigo, Spain (42.2400; -8.7200)");
    let saved = &shown.world.current().home;
    assert_eq!(
        (saved.label.as_str(), saved.point()),
        (VIGO, Some((42.24, -8.72)))
    );
}

#[gpui::test]
fn test_a_place_not_found_says_so_and_keeps_home(cx: &mut TestAppContext) {
    let mut shown = show(world(), cx);
    let home = set(&mut shown, "Atlantis");
    let error = home["error"].as_str().unwrap_or_default();
    assert!(error.starts_with("Place not found"), "{error}");
    assert_eq!(
        (&home["set"], &home["where"]),
        (&json!(false), &json!("Not set"))
    );
}

#[gpui::test]
fn test_the_location_service_down_says_why(cx: &mut TestAppContext) {
    let mut shown = show(world(), cx);
    *locked(&shown.world.model.unreachable) = true;
    let home = set(&mut shown, VIGO);
    let why = "The location service (OpenStreetMap) couldn't be reached. Check the connection and try again.";
    assert_eq!(home["error"], why);
    *locked(&shown.world.model.unreachable) = false;
    let home = set(&mut shown, VIGO);
    assert_eq!(home["error"], Value::Null, "usable again after a failure");
}

#[gpui::test]
fn test_set_home_looks_the_place_up_off_the_ui_with_the_button_dimmed(cx: &mut TestAppContext) {
    let mut shown = show(world(), cx);
    shown.world.model.answer(Answers::Held);
    type_place(&mut shown, VIGO);
    act!(shown, home, |home, cx| home.locate(cx));
    let home = shown.told()["home"].clone();
    assert_eq!(
        (&home["locating"], &home["set"]),
        (&json!(true), &json!(false))
    );
    act!(shown, home, |home, cx| home.locate(cx)); // Enter meanwhile asks nothing more
    shown.world.model.answer(Answers::AtOnce);
    assert_eq!(answered(&mut shown)["set"], true);
    assert_eq!(shown.world.model.runs_of("bounty-board-geocode-home"), 1);
}

#[gpui::test]
fn test_set_home_with_a_bug_in_the_lookup_says_so_and_undims_the_button(cx: &mut TestAppContext) {
    let mut shown = show(world(), cx);
    shown.world.model.answer(Answers::Panic);
    let home = set(&mut shown, VIGO);
    assert_eq!(home["error"], BUG);
    assert_eq!(home["locating"], false);
}

#[gpui::test]
fn unit_a_home_that_cannot_be_saved_says_so_under_the_field(cx: &mut TestAppContext) {
    let mut shown = show(world(), cx);
    shown.world.refuse_saves();
    let home = set(&mut shown, VIGO);
    let error = home["error"].as_str().unwrap_or_default();
    assert!(error.starts_with("Could not save the setting:"), "{error}");
}

#[gpui::test]
fn test_clearing_home(cx: &mut TestAppContext) {
    let mut shown = show(world().at_home(), cx);
    assert_eq!(shown.told()["home"]["place"], VIGO);
    act!(shown, home, |home, cx| home.clear(cx));
    let home = shown.told()["home"].clone();
    assert_eq!((&home["place"], &home["set"]), (&json!(""), &json!(false)));
    assert!(!shown.world.current().home.is_set());
}

#[gpui::test]
fn test_clearing_home_that_cannot_be_saved_says_so_and_leaves_the_field(cx: &mut TestAppContext) {
    let mut shown = show(world().at_home(), cx);
    shown.world.refuse_saves();
    let ((), log) = logs_at(Level::ERROR, || {
        act!(shown, home, |home, cx| home.clear(cx));
    });
    let said = shown.failure();
    assert!(said.starts_with("Could not save the setting:"), "{said}");
    assert!(log.contains("clearing home failed"), "{log}");
    let home = shown.told()["home"].clone();
    assert_eq!((&home["place"], &home["set"]), (&json!(VIGO), &json!(true)));
}

#[gpui::test]
fn test_setting_home_in_settings_searches_the_store_events_now(cx: &mut TestAppContext) {
    let world = world();
    world.change(|settings| settings.stores.enabled = true);
    let mut shown = show(world, cx);
    set(&mut shown, VIGO);
    assert_eq!(*locked(&shown.world.model.searches), 1);
}

#[gpui::test]
fn test_setting_home_leaves_the_search_alone_when_store_events_are_off(cx: &mut TestAppContext) {
    let world = world();
    world.change(|settings| settings.stores.enabled = false);
    let mut shown = show(world, cx);
    assert_eq!(set(&mut shown, VIGO)["set"], true);
    assert_eq!(*locked(&shown.world.model.searches), 0);
}

#[gpui::test]
fn test_a_place_that_is_not_found_searches_nothing(cx: &mut TestAppContext) {
    let world = world();
    world.change(|settings| settings.stores.enabled = true);
    let mut shown = show(world, cx);
    set(&mut shown, "Nowhereville");
    assert_eq!(*locked(&shown.world.model.searches), 0);
}

/// Opening the tab again shows the home picked on the map meanwhile, and drops what was typed and not set.
#[gpui::test]
fn unit_opening_the_tab_again_shows_the_home_that_is_saved(cx: &mut TestAppContext) {
    let mut shown = show(world(), cx);
    set(&mut shown, "Atlantis");
    shown.world.change(|settings| {
        "Map point".clone_into(&mut settings.home.label);
        settings.home.latitude = Some(1.0);
        settings.home.longitude = Some(2.0);
    });
    shown.again();
    let home = shown.told()["home"].clone();
    assert_eq!(
        (&home["place"], &home["error"]),
        (&json!("Map point"), &Value::Null)
    );
}

/// The tab is opened again while the answer is on its way: the place typed stays, and its answer is told.
#[gpui::test]
fn unit_a_place_being_looked_up_stays_when_the_tab_is_opened_again(cx: &mut TestAppContext) {
    let mut shown = show(world(), cx);
    shown.world.model.answer(Answers::Held);
    type_place(&mut shown, "Atlantis");
    act!(shown, home, |home, cx| home.locate(cx));
    shown.again();
    assert_eq!(shown.told()["home"]["place"], "Atlantis");
    shown.world.model.answer(Answers::AtOnce);
    assert!(answered(&mut shown)["error"].is_string());
}
