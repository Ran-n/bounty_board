/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:33.442741
+ Revised: 	2026/12/21 03:47:27.096646
*/

//! The tab as it is drawn and clicked: the ported cases of `tests/desktop/test_stores.py`.

use super::pages::Found;
use bounty_board_ui_shared::harness::{App, State};
use serde_json::{Value, json};

pub(super) fn listed() -> App {
    Found::Listed.open()
}

pub(super) fn saved(app: &App, what: &str, value: &Value) -> State {
    app.wait_for(what, |state| state.page()["saved"][what] == *value)
}

/// The IDs of the cards shown, in their order.
pub(super) fn cards(state: &State) -> Vec<i64> {
    let rows = state.page()["rows"].as_array().expect("the rows").iter();
    let rows = rows.filter_map(|row| row.as_str()?.strip_prefix("card "));
    rows.map(|id| id.parse().expect("an ID")).collect()
}

#[test]
fn rendered_a_store_name_opens_its_page_and_back_returns_to_the_list() {
    let app = listed();
    let rows = app.state().page()["rows"].clone();
    app.click("store-1");
    let state = saved(&app, "open_store", &json!(7));
    assert_eq!(state.page()["store"]["name"], "Dragon Cards");
    assert!(
        state.visible("stores-search").is_none(),
        "the filters stay with the list"
    );
    app.click("store-back");
    let state = saved(&app, "open_store", &Value::Null);
    assert_eq!(state.page()["rows"], rows, "the list did not come back");
    app.close();
}

#[test]
fn rendered_a_store_is_made_a_favourite_from_its_page() {
    let app = listed();
    app.click("store-1");
    app.wait_for("the store's page", |state| {
        state.visible("store-favourite").is_some()
    });
    app.click("store-favourite");
    saved(&app, "favourite_stores", &json!([7]));
    let state = app.wait_for("the button says so", |state| {
        state.page()["store"]["favourite"] == "Favourite store"
    });
    assert!(
        state.page()["store"]["alerts"]
            .as_str()
            .expect("words")
            .contains("always alert you")
    );
    app.click("store-favourite");
    saved(&app, "favourite_stores", &json!([]));
    app.click("store-back");
    saved(&app, "open_store", &Value::Null);
    app.close();
}

#[test]
fn rendered_favourites_only_and_show_past_are_saved() {
    let app = listed();
    for (name, key) in [
        ("stores-favourites", "favourites_only"),
        ("stores-past", "show_past"),
    ] {
        app.click(name);
        saved(&app, key, &json!(true));
        app.click(name);
        saved(&app, key, &json!(false));
    }
    app.close();
}

/// Where the slider's stop `at` of `stops` is, as a point in the window.
fn stop(app: &App, at: usize, stops: usize) -> (f64, f64) {
    let place = app.state().visible("stores-radius").expect("the slider");
    let (x, y) = place.centre();
    let (left, width) = (x - place.width / 2.0 + 8.0, place.width - 16.0);
    #[expect(clippy::cast_precision_loss, reason = "a few stops")]
    let part = at as f64 / (stops - 1) as f64;
    (left + width * part, y)
}

pub(super) fn stop_of(app: &App, km: i64) -> (f64, f64) {
    let state = app.state();
    let steps = state.page()["radius"]["steps"]
        .as_array()
        .expect("the stops")
        .clone();
    let at = steps
        .iter()
        .position(|step| *step == km)
        .expect("a stop there");
    stop(app, at, steps.len())
}

#[test]
fn rendered_the_radius_slider_narrows_at_once_and_widening_searches_again() {
    let app = listed();
    assert_eq!(cards(&app.state()), [1, 2]);
    let (from, ten) = (stop_of(&app, 25), stop_of(&app, 10));
    app.hold(from, ten);
    let state = app.wait_for("Hobby Port (22 km) gone", |state| cards(state) == [1]);
    assert_eq!(
        state.page()["saved"]["radius_km"],
        Value::Null,
        "saved only once let go"
    );
    app.release(ten);
    saved(&app, "radius_km", &json!(10));
    app.click_at(stop_of(&app, 150));
    saved(&app, "radius_km", &json!(150));
    let state = app.wait_for("Coruña Duel Hall found by a search", |state| {
        cards(state) == [1, 2, 5]
    });
    assert_eq!(state.page()["searches"], json!([150]));
    app.click("stores-radius-reset");
    saved(&app, "radius_km", &Value::Null);
    let state = app.wait_for("the list back", |state| cards(state) == [1, 2]);
    assert_eq!(state.page()["radius"]["reset"], false);
    app.close();
}

#[test]
fn rendered_every_card_shows_its_players_in_without_details() {
    let app = listed();
    let state = app.state();
    assert_eq!(state.page()["saved"]["open_details"], json!([]));
    let badge = |id: &str, text: &str| {
        let badges = state.page()["cards"][id]["details"]["badges"].clone();
        let badges = badges.as_array().expect("the badges").clone();
        let found = badges.into_iter().find(|badge| badge[0] == text);
        found.unwrap_or_else(|| panic!("no {text} on card {id}"))[1].clone()
    };
    assert_eq!(
        badge("1", "12 / 16 players"),
        "Plain",
        "open places not neutral"
    );
    assert_eq!(badge("2", "16 / 16 players"), "Removed", "full not marked");
    app.close();
}

/// The names of card 1's details drawn.
fn drawn_details(state: &State) -> Vec<String> {
    let names = state.names().into_iter();
    let names = names.filter(|name| name.starts_with("details-1-"));
    names.map(str::to_owned).collect()
}

/// Card 1's details panel grew from its `first` step, and shows more of TCG+'s facts.
fn assert_more_drawn(app: &App, first: &State) {
    let panel = first
        .visible("details-1-panel")
        .expect("the first step's panel");
    let state = app.wait_for("the second step drawn", |state| {
        let shown = state.visible("details-1-panel");
        shown.is_some_and(|more| more.height > panel.height)
    });
    let before = drawn_details(first);
    let more: Vec<String> = drawn_details(&state)
        .into_iter()
        .filter(|name| !before.contains(name))
        .collect();
    assert!(
        more.iter()
            .any(|name| name.starts_with("details-1-more-fact")),
        "no more details unfolded: {more:?}"
    );
}

#[test]
fn rendered_details_unfold_in_two_steps_and_are_saved() {
    let app = listed();
    app.click("details-1");
    saved(&app, "open_details", &json!([1]));
    app.wait_for("the first step", |state| {
        state.visible("details-1-more").is_some()
    });
    let first = app.state();
    app.click("details-1-more");
    saved(&app, "more_details", &json!([1]));
    assert_more_drawn(&app, &first);
    app.click("details-1");
    app.wait_for("the details saved as closed", |state| {
        let saved = &state.page()["saved"];
        saved["open_details"] == json!([]) && saved["more_details"] == json!([])
    });
    assert!(
        app.state().visible("details-1-panel").is_none(),
        "the details stayed open"
    );
    assert!(!app.errors().contains("ERROR"), "{}", app.errors());
    app.close();
}

#[test]
fn regression_rendered_the_filters_show_while_a_saved_store_page_is_read() {
    let app = Found::LoadingStorePage.open();
    let state = app.state();
    assert_eq!(state.page()["loaded"], false);
    assert_eq!(state.page()["open_store"], 7);
    for filter in [
        "stores-search",
        "stores-registered",
        "stores-type",
        "stores-favourites",
        "stores-past",
        "stores-radius",
    ] {
        assert!(
            state.visible(filter).is_some(),
            "{filter} hidden while loading"
        );
    }
    app.close();
}
