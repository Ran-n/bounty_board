/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:31.509447
+ Revised: 	2026/12/21 03:12:52.044957
*/

//! How the tab looks in each state with words of its own: dark and light, wide and narrow, and in Spanish at the least
//! width.

use super::{
    pages::Found,
    rendered::{cards, listed, saved, stop_of},
};
use bounty_board_ui_shared::harness::{App, Appearance};
use serde_json::{Value, json};

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;

/// Compares what is shown with its baselines. The pointer is out of the way, and the window is left wide and in
/// English.
fn assert_every_look(app: &App, state: &str) {
    for (look, appearance, language, width) in [
        ("dark", Appearance::Dark, "en", WIDE),
        ("light", Appearance::Light, "en", WIDE),
        ("narrow_dark", Appearance::Dark, "en", NARROW),
        ("narrow_light", Appearance::Light, "en", NARROW),
        ("narrow_spanish", Appearance::Dark, "es", NARROW),
    ] {
        app.resize(width, 820.0);
        app.look("gruvbox", appearance, language);
        app.hover_at((f64::from(width) - 6.0, 6.0));
        app.assert_looks(
            env!("CARGO_MANIFEST_DIR"),
            &format!("stores_{state}_{look}"),
        );
    }
    app.resize(WIDE, 820.0);
    app.look("gruvbox", Appearance::Dark, "en");
}

#[test]
fn rendered_stores_listed() {
    let app = listed();
    let state = app.state();
    assert_eq!(
        state.page()["rows"],
        json!(["SATURDAY 10 OCTOBER", "card 1", "card 2"])
    );
    assert_eq!(state.page()["count"], "2 of 4 store events");
    assert_every_look(&app, "listed");
    app.close();
}

#[test]
fn rendered_stores_being_read() {
    let app = Found::Loading.open();
    assert_eq!(app.state().page()["loaded"], false);
    assert_every_look(&app, "loading");
    app.close();
}

#[test]
fn rendered_stores_without_a_home() {
    let app = Found::Homeless.open();
    let nothing = app.state().page()["nothing"].clone();
    assert!(
        nothing
            .as_str()
            .expect("words")
            .starts_with("Set your home location"),
        "{nothing}"
    );
    assert_every_look(&app, "homeless");
    app.close();
}

#[test]
fn rendered_stores_none_match() {
    let app = listed();
    app.click("stores-favourites");
    let state = saved(&app, "favourites_only", &json!(true));
    let state = if state.page()["nothing"].is_null() {
        app.wait_for("nothing", |state| !state.page()["nothing"].is_null())
    } else {
        state
    };
    assert_eq!(
        state.page()["nothing"],
        "No store events match these filters."
    );
    assert_every_look(&app, "none_match");
    app.close();
}

#[test]
fn rendered_stores_a_favourite_stores_page_with_past_events() {
    let app = listed();
    app.click("stores-past");
    saved(&app, "show_past", &json!(true));
    app.click("store-1");
    app.wait_for("the store's page", |state| {
        state.visible("store-favourite").is_some()
    });
    app.click("store-favourite");
    let state = app.wait_for("starred", |state| {
        state.page()["store"]["favourite"] == "Favourite store"
    });
    assert_eq!(
        state.page()["rows"],
        json!([
            "store",
            "SATURDAY 10 OCTOBER",
            "card 1",
            "PAST EVENTS",
            "card 3"
        ])
    );
    assert_every_look(&app, "store_page");
    app.close();
}

#[test]
fn rendered_stores_a_store_with_nothing_to_come() {
    let app = listed();
    app.click("stores-past");
    saved(&app, "show_past", &json!(true));
    app.click("store-4");
    let state = saved(&app, "open_store", &json!(50));
    let state = if state.page()["rows"][1] == "No upcoming events at this store." {
        state
    } else {
        app.wait_for("the page", |state| {
            state.page()["rows"][1] == "No upcoming events at this store."
        })
    };
    assert_eq!(state.page()["store"]["name"], "Old Cards");
    assert_every_look(&app, "none_upcoming");
    app.close();
}

#[test]
fn rendered_stores_the_type_menu_open() {
    let app = listed();
    app.click("stores-type");
    let state = app.wait_for("the menu", |state| {
        state.visible("stores-type-Pirates Party").is_some()
    });
    let rows = state.page()["filters"]["types"]["rows"].clone();
    assert_eq!(
        rows,
        json!([
            ["All", null, "Yes"],
            ["Store Tournament", 1, "Yes"],
            ["Pirates Party", 1, "Yes"]
        ])
    );
    assert_every_look(&app, "types_open");
    app.close();
}

#[test]
fn rendered_stores_the_registered_filter_open() {
    let app = listed();
    app.click("stores-registered");
    let state = app.wait_for("the players", |state| {
        state.visible("stores-registered-1").is_some()
    });
    let options = state.page()["filters"]["registered"]["options"].clone();
    assert_eq!(options, json!(["All events", "Anyone registered", "ran"]));
    assert_every_look(&app, "registered_open");
    app.close();
}

#[test]
fn rendered_stores_searching_tcg_plus() {
    let app = Found::Searching.open();
    assert_eq!(app.state().page()["searching_tcg_plus"], "Searching TCG+…");
    assert_every_look(&app, "searching");
    app.close();
}

#[test]
fn rendered_stores_narrowed() {
    let app = listed();
    app.click_at(stop_of(&app, 10));
    let state = saved(&app, "radius_km", &json!(10));
    let state = if cards(&state) == [1] {
        state
    } else {
        app.wait_for("narrowed", |state| cards(state) == [1])
    };
    assert_eq!(state.page()["radius"]["label"], "Within 10 km");
    assert_eq!(state.page()["radius"]["reset"], true);
    assert_every_look(&app, "narrowed");
    app.close();
}

#[test]
fn rendered_stores_a_history_and_details_open() {
    let app = listed();
    app.click("event-1-history");
    app.wait_for("the history", |state| {
        !state.page()["cards"]["1"]["history"].is_null()
    });
    app.click("details-2");
    let state = app.wait_for("the details", |state| {
        state.page()["cards"]["2"]["details"]["open"] == true
    });
    let summary = &state.page()["cards"]["2"]["details"];
    assert_ne!(summary["summary"], Value::Null, "{summary}");
    assert_every_look(&app, "opened");
    app.close();
}

#[test]
fn rendered_stores_cancelled_removed_and_a_favourite() {
    let app = Found::Crossed.open();
    let state = app.state();
    assert_eq!(cards(&state), [1, 2, 3]);
    let lead = |id: &str| state.page()["cards"][id]["lead"].to_string();
    assert!(lead("2").contains("\"CANCELLED\""), "{}", lead("2"));
    assert!(lead("3").contains("\"REMOVED\""), "{}", lead("3"));
    let faded = |id: &str| state.page()["cards"][id]["faded"].clone();
    assert_eq!([faded("1"), faded("2"), faded("3")], [false, true, true]);
    assert!(
        state.visible("event-1-star").is_some(),
        "no star on the favourite"
    );
    let tcg_plus = |id: &str| state.page()["cards"][id]["tcg_plus"].clone();
    assert_eq!(
        [tcg_plus("1"), tcg_plus("2"), tcg_plus("3")],
        [true, true, false]
    );
    assert_every_look(&app, "crossed");
    app.resize(NARROW, 820.0);
    app.look("gruvbox", Appearance::Dark, "es");
    let state = app.state(); // in Spanish at the least width, the removed card's buttons are in sight
    for name in ["event-3-tcg-plus", "event-3-map"] {
        assert_eq!(
            state.visible(name),
            state.whole(name),
            "{name} out of sight"
        );
    }
    app.close();
}

/// A state whose list says why it is empty: `found`'s, in these words.
fn assert_nothing_looks(found: Found, words: &str, state: &str) {
    let app = found.open();
    let nothing = app.state().page()["nothing"].clone();
    assert!(
        nothing
            .as_str()
            .is_some_and(|nothing| nothing.starts_with(words)),
        "{nothing}"
    );
    assert_every_look(&app, state);
    app.close();
}

#[test]
fn rendered_stores_turned_off() {
    let words = "Store events are turned off (Settings → Store events).";
    assert_nothing_looks(Found::Off, words, "off");
}

#[test]
fn rendered_stores_none_found_yet() {
    let words = "No store events within 25 km yet.";
    assert_nothing_looks(Found::NoneYet, words, "none_yet");
}

#[test]
fn rendered_stores_none_registered() {
    let words = "No events with these players registered.";
    assert_nothing_looks(Found::NoneRegistered, words, "none_registered");
}

/// The page of the store whose link is `link`, in `found`, saying `words` of its alerts.
fn assert_alert_note_looks(found: Found, link: &str, words: &str, state: &str) {
    let app = found.open();
    app.click(link);
    let shown = app.wait_for("the store's page", |state| {
        state.visible("store-alerts").is_some()
    });
    let note = shown.page()["store"]["alerts"].clone();
    assert!(
        note.as_str().is_some_and(|note| note.contains(words)),
        "{note}"
    );
    assert_every_look(&app, state);
    app.close();
}

#[test]
fn rendered_stores_a_store_farther_than_the_alert_distance() {
    let words = "farther than your alert distance (10 km)";
    assert_alert_note_looks(Found::Listed, "store-2", words, "alert_far");
}

#[test]
fn rendered_stores_a_store_whose_type_does_not_alert() {
    let words = "Store Tournament events don't alert you";
    assert_alert_note_looks(Found::KindOff, "store-1", words, "alert_kind_off");
}

#[test]
fn rendered_stores_a_store_when_only_favourites_alert() {
    let words = "only favourite stores do";
    assert_alert_note_looks(
        Found::OnlyFavourites,
        "store-2",
        words,
        "alert_favourites_only",
    );
}
