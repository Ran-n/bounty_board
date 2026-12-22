/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:49.934037
+ Revised: 	2026/12/22 11:24:07.453670
*/

//! The Map tab in the whole window, on the demo world: the tournaments where they are, a pin's panel, the store events
//! beside them and picking home from Settings, as a person uses them; what was picked is there again after a restart.

use super::{again, assert_every_look_at, into_sight, on_tab, saved};
use bounty_board_ui_shared::harness::{App, State};
use serde_json::{Value, json};

/// The tab with its pins read.
fn pinned() -> App {
    let app = on_tab("map");
    app.wait_for("the pins", |state| tab(state)["loaded"] == true);
    app
}

fn tab(state: &State) -> &Value {
    &state.page()["shown"]
}

/// The names of the pins drawn.
fn pins(state: &State) -> Vec<String> {
    let pins = tab(state)["pins"].as_array().cloned().unwrap_or_default();
    pins.iter()
        .filter_map(|pin| pin["name"].as_str().map(str::to_owned))
        .collect()
}

/// A point of the map with no pin on it, below the middle.
fn open_ground(state: &State) -> (f64, f64) {
    let (x, y) = state.visible("map-stage").expect("the map").centre();
    (x.round(), (y + 40.0).round())
}

/// The map once every tile in view is drawn: a new width or look shows others, read a moment later.
fn every_tile(app: &App) -> State {
    app.wait_for("every tile", |state| {
        let tiles = &tab(state)["tiles"];
        tiles["pending"] == 0 && tiles["drawn"] == tiles["in_view"]
    })
}

#[test]
fn rendered_the_map_tab_shows_the_tournaments_where_they_are() {
    let app = pinned();
    let state = every_tile(&app);
    assert_eq!(pins(&state), ["pin-event-4", "pin-event-2", "pin-event-1"]);
    let status =
        "3 upcoming tournaments on the map · 1 not located yet (looked up in the background)";
    assert_eq!(tab(&state)["status"], status, "Sydney can't be found");
    assert_eq!(tab(&state)["home"]["tooltip"], "Home: Vigo, Spain");
    assert_every_look_at(&app, "map/pins", |app| {
        every_tile(app);
    });
    assert_eq!(app.errors(), "");
    app.close();
}

/// A pin opens its tournament's panel; the Stores chip adds the store events, and is on again after a restart.
#[test]
fn rendered_a_pin_opens_its_panel_and_the_stores_chip_is_there_after_a_restart() {
    let app = pinned();
    app.click("pin-event-2-dot");
    let state = app.wait_for("Bordeaux's panel", |state| {
        tab(state)["panel"]["kind"] == "tournament"
    });
    assert!(
        tab(&state)["panel"].to_string().contains("Bordeaux"),
        "{}",
        tab(&state)["panel"]
    );
    assert_every_look_at(&app, "map/panel", |app| {
        every_tile(app);
    });
    app.click("map-stores");
    let state = app.wait_for("the stores", |state| {
        tab(state)["stores"] == true && pins(state).iter().any(|pin| pin.starts_with("pin-store"))
    });
    assert!(!state.page()["shown"]["status"].is_null());
    app.wait_for("the chip saved", |_| {
        saved(app.home())["view"]["map"]["stores"] == true
    });
    let app = again(app);
    let state = app.wait_for("the stores again", |state| {
        state.page()["tab"] == "map" && pins(state).iter().any(|pin| pin.starts_with("pin-store"))
    });
    assert_eq!(tab(&state)["stores"], true);
    app.close();
}

/// Settings' "Pick on map" opens the Map tab waiting for a click.
fn picking() -> App {
    let app = on_tab("settings");
    into_sight(&app, ("settings", "home-pick"));
    app.click("home-pick");
    app.wait_for("the Map tab, picking", |state| {
        state.page()["tab"] == "map"
            && tab(state)["picking"] == true
            && tab(state)["loaded"] == true
    });
    app
}

#[test]
fn test_settings_pick_on_map_opens_the_map_in_picking_mode() {
    let app = picking();
    let state = app.wait_for("the cancel button", |state| {
        state.visible("map-cancel-pick").is_some()
    });
    assert_eq!(state.page()["title"], "Map");
    let status = tab(&state)["status"].as_str().unwrap_or_default();
    assert!(status.starts_with("Click the map"), "{status}");
    app.wait_for("the Map tab saved as open", |_| {
        saved(app.home())["view"]["tab"] == "map"
    });
    app.close();
}

#[test]
fn test_pick_on_map_opens_the_map_and_a_click_sets_home() {
    let app = picking();
    let state = app.wait_for("the cancel button", |state| {
        state.visible("map-cancel-pick").is_some()
    });
    app.click_at(open_ground(&state));
    app.wait_for("home picked on the map", |state| {
        tab(state)["picking"] == false
    });
    app.wait_for("home saved", |_| {
        saved(app.home())["home"]["label"]
            .as_str()
            .is_some_and(|label| label.starts_with("Map point"))
    });
    let log = app.log();
    assert!(log.contains("home pick on the map started"), "{log}");
    assert!(log.contains("home location picked on the map"), "{log}");
    assert_eq!(saved(app.home())["view"]["tab"], json!("map"));
    app.close();
}
