/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.171837
+ Revised: 	2026/12/22 17:15:50.090632
*/

//! The Stores tab in the whole window, on the demo world: the store events near home by day, a store's own page, the
//! filters and the Map buttons, as a person uses them; what was picked and opened is there again after a restart.

use super::{again, assert_every_look, into_sight, on_tab, saved};
use bounty_board::demo::outside::asked;
use bounty_board_map::FOCUS_ZOOM;
use bounty_board_stores::testing::NEAR;
use bounty_board_ui_shared::harness::{App, State};
use serde_json::{Value, json};
use std::path::Path;

/// The tab with the store events read.
fn listed() -> App {
    let app = on_tab("stores");
    app.wait_for("the store events", |state| tab(state)["loaded"] == true);
    app
}

fn tab(state: &State) -> &Value {
    &state.page()["shown"]
}

/// Every page of a store event the made-up TCG+ was asked for, in the order asked.
fn pages_read(home: &Path) -> Vec<Value> {
    let asked = asked(home).into_iter();
    asked
        .filter(|(port, _)| port == "store event page")
        .map(|(_, said)| said)
        .collect()
}

#[test]
fn rendered_the_stores_tab_lists_the_store_events_by_day() {
    let app = listed();
    let state = app.state();
    let rows = json!([
        "SATURDAY 10 OCTOBER",
        "card 101",
        "SUNDAY 11 OCTOBER",
        "card 104",
        "SATURDAY 17 OCTOBER",
        "card 102",
        "SATURDAY 24 OCTOBER",
        "card 103"
    ]);
    assert_eq!(tab(&state)["rows"], rows);
    assert_eq!(tab(&state)["count"], "4 of 4 store events");
    let dragon = &tab(&state)["cards"]["101"];
    assert_eq!(
        (&dragon["store"], &dragon["favourite"]),
        (&json!("Dragon Cards"), &json!(true))
    );
    let pontevedra = &tab(&state)["cards"]["102"]["entry"]["chips"][0];
    assert_eq!(pontevedra["text"], "anaplays registered");
    assert_every_look(&app, "stores/listed");
    app.close();
}

/// A store's name opens its page in place of the list, without the filters; Back brings both again. The page open is
/// there again after a restart.
#[test]
fn rendered_a_stores_page_opens_in_place_and_is_there_after_a_restart() {
    let app = listed();
    app.click("store-102");
    let state = app.wait_for("Pontevedra Games' page", |state| {
        tab(state)["store"]["name"] == "Pontevedra Games"
    });
    assert_eq!(tab(&state)["filters_shown"], false);
    assert_eq!(tab(&state)["rows"][0], "store");
    assert_every_look(&app, "stores/store_page");
    app.wait_for("the page saved", |_| {
        saved(app.home())["view"]["stores"]["open_store"] == 8
    });
    let app = again(app);
    let state = app.wait_for("the page again", |state| {
        tab(state)["store"]["name"] == "Pontevedra Games"
    });
    assert_eq!(state.page()["tab"], "stores");
    app.click("store-back");
    let state = app.wait_for("the list", |state| tab(state)["store"].is_null());
    assert_eq!(tab(&state)["filters_shown"], true);
    app.close();
}

/// "Favourites only" and the search are saved; the next start lists the same.
#[test]
fn rendered_the_stores_filters_are_there_after_a_restart() {
    let app = listed();
    app.click("stores-favourites");
    app.wait_for("Dragon Cards alone", |state| {
        tab(state)["count"] == "1 of 4 store events"
    });
    app.wait_for("saved", |_| {
        saved(app.home())["view"]["stores"]["favourites_only"] == true
    });
    let app = again(app);
    let state = app.wait_for("the list again", |state| tab(state)["loaded"] == true);
    assert_eq!(tab(&state)["filters"]["favourites_only"], true);
    assert_eq!(tab(&state)["count"], "1 of 4 store events");
    app.close();
}

#[test]
fn test_the_map_button_opens_the_map_tab_on_the_store() {
    let app = listed();
    app.click("event-101-map");
    let state = app.wait_for("the Map tab on Dragon Cards", |state| {
        state.page()["tab"] == "map" && tab(state)["panel"]["title"] == "Dragon Cards"
    });
    assert_eq!(tab(&state)["panel"]["kind"], "store");
    app.wait_for("the Map tab saved as open", |_| {
        saved(app.home())["view"]["tab"] == "map"
    });
    assert!(
        state.links().is_empty(),
        "never Google Maps for a store the map has"
    );
    app.close();
}

#[test]
fn test_stores_map_button_focuses_the_store_in_the_app() {
    let app = listed();
    app.click("event-104-map");
    let at_the_store = json!([NEAR.latitude, NEAR.longitude, FOCUS_ZOOM]);
    let state = app.wait_for("the Map tab on Hobby Port", |state| {
        state.page()["tab"] == "map"
            && tab(state)["panel"]["title"] == "Hobby Port"
            && tab(state)["camera"] == at_the_store
    });
    assert_eq!(state.page()["title"], "Map");
    assert_eq!(tab(&state)["panel"]["kind"], "store");
    assert_eq!(tab(&state)["panel"]["address"], "Rúa Colón 4, 36201 Vigo");
    app.wait_for("the Map tab saved as open", |_| {
        saved(app.home())["view"]["tab"] == "map"
    });
    let stores: Vec<&Value> = tab(&state)["pins"]
        .as_array()
        .expect("the pins")
        .iter()
        .filter(|pin| {
            pin["name"]
                .as_str()
                .is_some_and(|name| name.starts_with("pin-store"))
        })
        .collect();
    assert_eq!(
        stores.len(),
        1,
        "only the store looked at: the chip is off: {stores:?}"
    );
    assert_eq!(tab(&state)["stores"], false);
    assert!(state.links().is_empty());
    app.close();
}

#[test]
fn test_store_without_coordinates_falls_back_to_google_maps() {
    let app = listed();
    into_sight(&app, ("stores-list", "event-103-map"));
    app.click("event-103-map");
    // The link opens, then the message says so: a frame drawn between the two has only the link.
    let state = app.wait_for("Google Maps opened and told", |state| {
        let told = state.messages();
        !state.links().is_empty() && told.iter().any(|(_, words)| words.contains("Google Maps"))
    });
    let link = state.links()[0];
    assert!(
        link.starts_with("https://www.google.com/maps") && link.contains("Coru"),
        "{link}"
    );
    assert_eq!(state.page()["tab"], "stores", "the tab stays");
    app.close();
}

/// What the Stores tab's card read of an event's page is what the Map tab's store panel shows: it isn't read again.
#[test]
fn test_details_opened_on_the_stores_tab_show_on_the_map_too() {
    let app = listed();
    app.click("details-101");
    app.wait_for("the details", |state| {
        tab(state)["cards"]["101"]["details"]["open"] == true
            && tab(state)["cards"]["101"]["details"]["reading"] == false
    });
    let state = app.state();
    let read = pages_read(app.home());
    assert!(
        read.contains(&json!(101)),
        "the card read its page: {read:?}"
    );
    let cards = tab(&state)["cards"].as_object().expect("the cards");
    let own = |id: &Value| cards.contains_key(&id.to_string());
    assert!(
        read.iter().all(own),
        "only the Stores tab's cards: {read:?}"
    );
    app.click("event-101-map");
    // settled: any read the panel's cards started is done, so the log has it
    let state = app.wait_for("the store panel, nothing read", |state| {
        let panel = &tab(state)["panel"];
        let events = panel["events"].as_array().map_or(&[][..], Vec::as_slice);
        panel["title"] == "Dragon Cards"
            && !events.is_empty()
            && events
                .iter()
                .all(|event| event["details"]["reading"] == false)
    });
    let panel = tab(&state)["panel"].to_string();
    assert!(panel.contains("12 / 16 players"), "{panel}");
    assert_eq!(
        pages_read(app.home()),
        read,
        "the Map reads no event's page at all"
    );
    app.close();
}
