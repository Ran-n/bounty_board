/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:51:33.387544
+ Revised: 	2026/12/21 03:12:52.554140
*/

//! A change the settings refuse: the control goes back to what is saved and one message says why, while what was typed
//! in the search stays and keeps filtering. Python kept every such change on screen (see `design-decisions.md`).

use super::{
    made_up::{RAN, World, around, stocked},
    support::Shown,
};
use crate::StoresTab;
use bounty_board_core::option_filter::Toggle;
use bounty_board_settings::{LoadProblem, view_state::StoreFilters};
use gpui::{Context, TestAppContext};
use serde_json::{Value, json};

/// The settings are locked from now on.
fn lock(world: &World) {
    *world.settings.problem.lock().expect("the problem") = Some(LoadProblem::Locked);
}

/// One message on screen, an error saying the setting could not be saved.
fn assert_one_refusal(shown: &mut Shown<'_>) {
    let messages = shown.messages();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].0, "an error: {messages:?}");
    assert!(
        messages[0].1.starts_with("Could not save the setting:"),
        "{messages:?}"
    );
}

/// `change`, refused: the filters as told and as saved are what they were before it, and it is said once.
fn assert_taken_back(
    world: &World,
    cx: &mut TestAppContext,
    change: impl FnOnce(&mut StoresTab, &mut Context<StoresTab>),
) {
    let mut shown = Shown::new(world, cx);
    let (filters, rows) = (shown.told()["filters"].take(), shown.told()["rows"].take());
    let saved = shown.saved(world);
    lock(world);
    shown.change(change);
    assert_one_refusal(&mut shown);
    assert_eq!(shown.told()["filters"], filters, "the control is put back");
    assert_eq!(shown.told()["rows"], rows, "the list is as before");
    assert_eq!(shown.saved(world), saved);
}

#[gpui::test]
fn test_a_refused_favourites_only_switch_goes_back(cx: &mut TestAppContext) {
    assert_taken_back(&stocked(), cx, |tab, cx| {
        tab.change(|list| list.favourites_only = true, cx);
    });
}

#[gpui::test]
fn test_a_refused_show_past_switch_goes_back(cx: &mut TestAppContext) {
    assert_taken_back(&stocked(), cx, |tab, cx| {
        tab.change(|list| list.show_past = true, cx);
    });
}

#[gpui::test]
fn test_a_refused_type_goes_back(cx: &mut TestAppContext) {
    assert_taken_back(&stocked(), cx, |tab, cx| {
        tab.change(|list| list.types.toggle(Toggle::of("Store Tournament")), cx);
    });
}

#[gpui::test]
fn test_a_refused_registered_pick_goes_back(cx: &mut TestAppContext) {
    let world = World::signed_in(&[RAN]).at_home();
    world.found(vec![super::made_up::dragon(), super::made_up::hobby()]);
    world.cards.enter(RAN, &[1]);
    assert_taken_back(&world, cx, |tab, cx| {
        tab.change(|list| list.registered.pick(&RAN.to_string()), cx);
    });
}

#[gpui::test]
fn test_a_refused_history_stays_closed(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    lock(&world);
    shown.change(|tab, cx| tab.toggle_history(1, cx));
    assert_one_refusal(&mut shown);
    assert_eq!(shown.told()["cards"]["1"]["history"], Value::Null);
    assert!(shown.saved(&world).history_open.is_empty());
}

#[gpui::test]
fn test_a_refused_search_stays_typed_and_filters(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    lock(&world);
    shown.search("hobby");
    assert_one_refusal(&mut shown);
    assert_eq!(shown.told()["filters"]["query"], "hobby");
    assert_eq!(shown.told()["count"], "1 of 3 store events");
    assert_eq!(shown.saved(&world).query, StoreFilters::default().query);
}

/// The stop of `km` on the slider.
fn stop(shown: &mut Shown<'_>, km: i64) -> usize {
    let at = shown.tab.read_with(shown.cx, |tab, _| {
        tab.slider.steps().iter().position(|step| *step == km)
    });
    at.unwrap_or_else(|| panic!("no stop at {km} km"))
}

fn radius(shown: &mut Shown<'_>) -> Value {
    let told = shown.told()["radius"].take();
    json!([told["km"], told["label"], told["reset"]])
}

#[gpui::test]
fn test_a_refused_radius_puts_the_slider_back(cx: &mut TestAppContext) {
    let world = around();
    let mut shown = Shown::new(&world, cx);
    let (before, listed) = (radius(&mut shown), shown.listed());
    assert_eq!(before, json!([25, "Within 25 km", false]));
    lock(&world);
    let ten = stop(&mut shown, 10);
    shown.change(|tab, cx| tab.radius_moved(ten, cx));
    assert_eq!(
        shown.listed(),
        [1],
        "the list follows the slider while it moves"
    );
    shown.change(|tab, cx| tab.radius_picked(ten, cx));
    assert_one_refusal(&mut shown);
    assert_eq!(radius(&mut shown), before, "the slider is put back");
    assert_eq!(shown.listed(), listed, "the list with it");
    assert_eq!(shown.saved(&world).radius_km, None);
}

#[gpui::test]
fn test_a_refused_reset_keeps_the_radius_picked(cx: &mut TestAppContext) {
    let world = around();
    let mut shown = Shown::new(&world, cx);
    let ten = stop(&mut shown, 10);
    shown.change(|tab, cx| tab.radius_picked(ten, cx));
    assert_eq!(shown.saved(&world).radius_km, Some(10));
    lock(&world);
    shown.change(StoresTab::radius_reset);
    assert_one_refusal(&mut shown);
    assert_eq!(radius(&mut shown), json!([10, "Within 10 km", true]));
    assert_eq!(shown.listed(), [1]);
    assert_eq!(shown.saved(&world).radius_km, Some(10));
}

#[gpui::test]
fn test_a_store_page_opens_even_when_that_cannot_be_saved(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    lock(&world);
    shown.open_store(Some(30));
    assert_one_refusal(&mut shown);
    assert_eq!(
        shown.told()["store"]["name"],
        "Hobby Port",
        "the page is where the user went"
    );
    assert_eq!(shown.saved(&world).open_store, None);
}
