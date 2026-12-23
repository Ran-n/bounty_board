/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.512778
+ Revised: 	2026/12/23 17:52:37.881726
*/

//! How the tab looks in each state, against its reviewed baselines: dark and light, wide and narrow, and in Spanish.

use super::{
    pages::Found,
    rendered::{drawn, opened},
};
use bounty_board_ui_shared::harness::{App, Appearance};

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;

/// Compares what is shown with its baselines: dark and light, wide and narrow, and in Spanish, the language with the
/// longest words, at the least width. The pointer is out of the way, every tile is in, and the window is left wide
/// and in English.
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
        app.wait_for("the new size", |state| state.size()[0] == f64::from(width));
        drawn(app);
        app.assert_looks(env!("CARGO_MANIFEST_DIR"), &format!("map_{state}_{look}"));
    }
    app.resize(WIDE, 820.0);
    app.look("gruvbox", Appearance::Dark, "en");
}

/// The page in `found`, its look checked.
fn looks(found: Found, state: &str) {
    let app = opened(found);
    assert_every_look(&app, state);
    app.close();
}

#[test]
fn rendered_map_pins() {
    looks(Found::Pins, "pins");
}

#[test]
fn rendered_map_stores() {
    looks(Found::Stores, "stores");
}

#[test]
fn rendered_map_tournament_panel() {
    let app = opened(Found::Tournament);
    app.wait_for("the prizes and the strip", |state| {
        let porto = &state.page()["panel"]["tournaments"][0];
        porto["prizes"].is_array() && porto["strip"].is_array()
    });
    assert_every_look(&app, "tournament_panel");
    app.close();
}

#[test]
fn rendered_map_store_panel() {
    let app = opened(Found::StorePanel);
    app.wait_for("the details", |state| {
        state.page()["panel"]["events"][0]["details"]["summary"].is_object()
    });
    assert_every_look(&app, "store_panel");
    app.close();
}

#[test]
fn rendered_map_shared_spot() {
    let app = opened(Found::Shared);
    app.wait_for("the list", |state| {
        state.page()["panel"]["kind"] == "chooser"
    });
    assert_every_look(&app, "shared_spot");
    app.close();
}

#[test]
fn rendered_map_picking_home() {
    looks(Found::Picking, "picking_home");
}

#[test]
fn rendered_map_tiles_down() {
    let app = opened(Found::TilesDown);
    let state = app.wait_for("the note", |state| {
        state.visible("map-tiles-note").is_some()
    });
    assert_eq!(state.page()["tiles_note"], true);
    assert_every_look(&app, "tiles_down");
    app.close();
}

#[test]
fn rendered_map_credits() {
    let app = opened(Found::Pins);
    app.click("map-credits");
    app.wait_for("the credits", |state| {
        state.visible("map-credits-list").is_some()
    });
    assert_every_look(&app, "credits");
    app.close();
}

#[test]
fn rendered_map_loading() {
    let app = Found::Loading.open();
    let state = app.wait_for("the status", |state| state.visible("map-status").is_some());
    assert_eq!(state.page()["status"], "Loading…");
    assert_every_look(&app, "loading");
    app.close();
}

#[test]
fn rendered_map_empty() {
    looks(Found::Empty, "empty");
}

/// Escape gives the ring back to the map.
#[test]
fn rendered_map_from_the_keyboard() {
    let app = opened(Found::Pins);
    app.click("map-stage");
    // The ring shows once Tab is used: on to the first zoom button, and back.
    app.shortcut("tab");
    app.shortcut("shift-tab");
    app.shortcut("left");
    app.wait_for("the ring on a pin", |state| {
        state.whole("map-pin-ring").is_some()
    });
    assert_every_look(&app, "ringed_pin");
    app.shortcut("escape");
    app.wait_for("the ring on the map", |state| {
        state.whole("map-pin-ring").is_none()
    });
    drawn(&app);
    app.assert_looks(env!("CARGO_MANIFEST_DIR"), "map_ringed_map_dark");
    app.close();
}
