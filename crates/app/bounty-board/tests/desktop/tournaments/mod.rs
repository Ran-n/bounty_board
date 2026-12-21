/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.219087
+ Revised: 	2026/12/21 18:28:47.587237
*/

//! The Tournaments tab in the whole window, on the demo world: the tournaments by month, their filters, a card's panels
//! and its Map button, as a person uses them; what was picked and opened is there again after a restart.

use super::{again, assert_every_look, on_tab, saved};
use bounty_board_ui_shared::harness::{App, State};
use serde_json::{Value, json};

/// The tab with the tournaments read.
fn listed() -> App {
    let app = on_tab("regionals");
    app.wait_for("the tournaments", |state| tab(state)["loaded"] == true);
    app
}

fn tab(state: &State) -> &Value {
    &state.page()["shown"]
}

/// The cities of the cards, month by month.
fn months(state: &State) -> Value {
    tab(state)["months"].clone()
}

#[test]
fn rendered_the_tournaments_tab_lists_the_tournaments() {
    let app = listed();
    let state = app.state();
    let expected = json!([
        ["October 2026", ["Sydney, Australia", "Porto, Portugal"]],
        ["November 2026", ["Bordeaux, France"]],
        ["December 2026", ["Madrid, Spain"]],
    ]);
    assert_eq!(months(&state), expected);
    assert_eq!(tab(&state)["count"], "4 of 4 tournaments");
    let porto = &tab(&state)["cards"]["1"];
    assert_eq!(porto["going"], "anaplays, brunocosta");
    assert_eq!(
        porto["badges"],
        json!(["REGIONAL", "NEW", "in 20d", "€25 entry", "121 km"])
    );
    let bordeaux = &tab(&state)["cards"]["2"];
    assert_eq!(bordeaux["badges"][2], "CHANGED");
    assert_eq!(bordeaux["history"], "History");
    assert!(
        !tab(&state)["cards"]["3"].to_string().contains(" km\""),
        "Sydney couldn't be placed: no distance"
    );
    assert_every_look(&app, "tournaments/listed");
    assert_eq!(app.errors(), "");
    app.close();
}

/// A card's prize table, players' strip and history open in place and stay open after a restart.
#[test]
fn rendered_a_cards_panels_open_in_place_and_are_there_after_a_restart() {
    let app = listed();
    app.click("tournament-2-history");
    let state = app.wait_for("Bordeaux's history", |state| {
        tab(state)["cards"]["2"]["history_lines"] == 1
    });
    assert_eq!(tab(&state)["cards"]["2"]["history"], "Hide history");
    app.click("tournament-1-prizes");
    app.wait_for("the prize table", |state| {
        tab(state)["cards"]["1"]["prizes"] == true
    });
    app.click("tournament-1-going");
    app.wait_for("the players' strip", |state| {
        tab(state)["cards"]["1"]["players"] == true
    });
    app.wait_for("all three saved", |_| {
        let view = &saved(app.home())["view"]["regionals"];
        view["prizes_open"] == json!([1])
            && view["players_open"] == json!([1])
            && view["expanded"] == json!([2])
    });
    assert_every_look(&app, "tournaments/opened");
    let app = again(app);
    let state = app.wait_for("the panels again", |state| {
        let cards = &tab(state)["cards"];
        cards["1"]["prizes"] == true
            && cards["1"]["players"] == true
            && cards["2"]["history_lines"] == 1
    });
    assert_eq!(state.page()["tab"], "regionals");
    app.close();
}

/// The region chips, "Show past" and the search are saved as they change; the next start shows the same list.
#[test]
fn rendered_the_tournaments_filters_are_there_after_a_restart() {
    let app = listed();
    app.click("tournaments-region-Oceania");
    app.wait_for("Sydney left out", |state| {
        tab(state)["count"] == "3 of 4 tournaments"
    });
    app.click("tournaments-past");
    app.wait_for("both saved", |_| {
        let view = &saved(app.home())["view"]["regionals"];
        view["show_past"] == true && view["regions"] == json!(["Europe"])
    });
    let app = again(app);
    let state = app.wait_for("the list again", |state| tab(state)["loaded"] == true);
    let filters = &tab(&state)["filters"];
    assert_eq!(
        (&filters["past"], &filters["regions"]),
        (&json!(true), &json!({"Europe": true, "Oceania": false}))
    );
    assert_eq!(tab(&state)["count"], "3 of 4 tournaments");
    app.close();
}

#[test]
fn test_the_map_button_opens_the_map_tab_on_the_venue() {
    let app = listed();
    app.click("tournament-1-map");
    let state = app.wait_for("the Map tab on Porto", |state| {
        state.page()["tab"] == "map" && tab(state)["panel"]["title"].is_string()
    });
    assert_eq!(state.page()["title"], "Map");
    assert!(
        tab(&state)["panel"].to_string().contains("Porto"),
        "{}",
        tab(&state)["panel"]
    );
    app.wait_for("the Map tab saved as open", |_| {
        saved(app.home())["view"]["tab"] == "map"
    });
    assert!(
        state.links().is_empty(),
        "never Google Maps for a place the map has"
    );
    app.close();
}

#[test]
fn test_map_button_on_an_unlocated_venue_falls_back_to_google_maps() {
    let app = listed();
    app.click("tournament-3-map");
    // The link and the message that says so come one after the other: wait for both.
    let state = app.wait_for("Google Maps and its message", |state| {
        !state.links().is_empty()
            && state
                .messages()
                .iter()
                .any(|(_, words)| words.contains("Google Maps"))
    });
    let link = state.links()[0];
    assert!(
        link.starts_with("https://www.google.com/maps") && link.contains("Sydney"),
        "{link}"
    );
    assert_eq!(state.page()["tab"], "regionals", "the tab stays");
    let told = state.messages();
    assert!(
        told.iter().any(|(_, words)| words.contains("Google Maps")),
        "{told:?}"
    );
    app.close();
}

#[test]
fn test_card_map_button_opens_the_map_tab_on_that_event() {
    let app = listed();
    app.click("tournament-2-map");
    let state = app.wait_for("the Map tab on Bordeaux", |state| {
        state.page()["tab"] == "map" && tab(state)["panel"]["kind"] == "tournament"
    });
    assert_eq!(state.page()["title"], "Map");
    assert_eq!(tab(&state)["panel"]["title"], "Bordeaux, France");
    app.close();
}
