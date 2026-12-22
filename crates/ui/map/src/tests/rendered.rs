/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:21.366142
+ Revised: 	2026/12/22 18:20:26.308978
*/

//! The tab as it is drawn and clicked: the ported cases of `tests/desktop/test_map.py`, the cases of
//! `tests/ui` only a click on a real window can show, and the helpers of `looks`.

use super::pages::Found;
use bounty_board_ui_shared::harness::{App, Place, State};
use image::RgbImage;
use serde_json::{Value, json};

/// The page in `found`, its data read and every tile in sight drawn.
pub fn opened(found: Found) -> App {
    let app = found.open();
    app.wait_for("the map", |state| state.page()["loaded"] == true);
    drawn(&app);
    app
}

/// Waits until no tile is on its way and every one in sight is drawn (or they don't come); no map, no tiles.
pub fn drawn(app: &App) -> State {
    app.wait_for("the tiles", |state| {
        let (page, tiles) = (state.page(), &state.page()["tiles"]);
        let all = tiles["drawn"] == tiles["in_view"] || page["tiles_note"] == true;
        state.whole("map-stage").is_none() || (tiles["pending"] == 0 && all)
    })
}

/// Waits until what was saved of `what` is `value`.
fn saved(app: &App, what: &str, value: &Value) -> State {
    app.wait_for(what, |state| state.page()["saved"][what] == *value)
}

/// How many pixels of the map tell `a` from `b`.
fn changed(a: &RgbImage, b: &RgbImage) -> usize {
    let pairs = a.pixels().zip(b.pixels());
    pairs
        .filter(|(x, y)| x.0.iter().zip(y.0).any(|(p, q)| p.abs_diff(q) > 8))
        .count()
}

/// The share of `place` (a percentage) where `a` and `b` differ, as Python's `changed` measures a box.
fn changed_in(a: &RgbImage, b: &RgbImage, place: Place) -> f64 {
    let crop = |image: &RgbImage| {
        // Whole pixels of the window: the place's edges are rounded inwards.
        let (left, top) = (place.left.ceil() as u32, place.top.ceil() as u32);
        let right = ((place.left + place.width).floor() as u32).min(image.width());
        let bottom = ((place.top + place.height).floor() as u32).min(image.height());
        image::imageops::crop_imm(image, left, top, right - left, bottom - top).to_image()
    };
    let (a, b) = (crop(a), crop(b));
    let area = f64::from(a.width() * a.height()).max(1.0);
    changed(&a, &b) as f64 * 100.0 / area
}

/// Where a store event's details unfold: the store panel below the event's Details button.
fn below_details(state: &State) -> Place {
    let panel = state.whole("map-panel").expect("the panel");
    let button = state.whole("details-1").expect("the Details button");
    let top = button.top + button.height;
    Place {
        top,
        height: panel.top + panel.height - top,
        ..panel
    }
}

/// Rest the pointer where nothing answers it, so no hint is drawn into a picture: left on the Details button, its
/// hint came down over the place the details had folded from once a slow runner let the hint's delay pass.
fn rest_pointer(app: &App) {
    let [width, _] = app.state().size();
    app.hover_at((width - 6.0, 6.0));
}

pub fn zoom(state: &State) -> f64 {
    state.page()["camera"][2].as_f64().expect("a zoom")
}

#[test]
fn rendered_a_pin_opens_its_panel_and_the_cross_closes_it() {
    let app = opened(Found::Pins);
    let plain = app.picture();
    app.click("pin-event-2-dot");
    let state = app.wait_for("Bordeaux's panel", |state| {
        state.visible("map-panel").is_some()
    });
    assert_eq!(state.page()["panel"]["title"], "Bordeaux, France");
    assert!(
        changed(&plain, &app.picture()) > 1000,
        "no panel beside the map"
    );
    app.click("map-panel-close");
    app.wait_for("the panel closed", |state| {
        state.whole("map-panel").is_none()
    });
    app.close();
}

#[test]
fn rendered_the_zoom_buttons_zoom_the_map() {
    let app = opened(Found::Pins);
    let (before, at) = (app.picture(), zoom(&app.state()));
    app.click("map-zoom-in");
    app.wait_for("closer", |state| (zoom(state) - (at + 1.0)).abs() < 1e-9);
    drawn(&app);
    let zoomed = app.picture();
    assert!(
        changed(&before, &zoomed) > 1000,
        "zooming in changed nothing"
    );
    app.click("map-zoom-out");
    app.wait_for("back", |state| (zoom(state) - at).abs() < 1e-9);
    drawn(&app);
    assert!(
        changed(&zoomed, &app.picture()) > 1000,
        "zooming out changed nothing"
    );
    app.close();
}

#[test]
fn rendered_show_every_pin_brings_back_the_opening_view() {
    let app = opened(Found::Pins);
    let (opening, camera) = (app.picture(), app.state().page()["camera"].clone());
    for _ in 0..3 {
        app.click("map-zoom-in");
    }
    app.wait_for("three levels closer", |state| {
        zoom(state) > camera[2].as_f64().expect("a zoom") + 2.5
    });
    drawn(&app);
    let zoomed = app.picture();
    assert!(
        changed(&opening, &zoomed) > 1000,
        "zooming in changed nothing"
    );
    app.click("map-show-all");
    app.wait_for("every pin framed", |state| state.page()["camera"] == camera);
    drawn(&app);
    let framed = app.picture();
    assert!(
        changed(&zoomed, &framed) > 1000,
        "show every pin left the camera where it was"
    );
    assert!(
        changed(&opening, &framed) < changed(&opening, &zoomed) / 2,
        "not the opening view again"
    );
    app.close();
}

#[test]
fn rendered_store_events_on_the_map_is_saved() {
    let app = opened(Found::Pins);
    app.click("map-stores");
    saved(&app, "stores", &json!(true));
    app.click("map-stores");
    saved(&app, "stores", &json!(false));
    app.close();
}

#[test]
fn rendered_a_region_chip_is_saved() {
    let app = opened(Found::Pins);
    app.click("map-region-Oceania");
    saved(&app, "regions", &json!(["Europe"]));
    app.click("map-region-Oceania");
    saved(&app, "regions", &Value::Null);
    app.close();
}

/// Clicks the pin `store` shares until it stands alone in sight.
fn zoom_until_alone(app: &App, store: &str) {
    for _ in 0..4 {
        let state = drawn(app);
        let pins = state.page()["pins"].as_array().expect("the pins").clone();
        let shared = pins.iter().find(|pin| {
            pin["tooltip"]
                .as_str()
                .is_some_and(|tip| tip.contains(store))
        });
        let shared = shared.unwrap_or_else(|| panic!("a pin with {store}"));
        let name = shared["name"].as_str().expect("a name");
        let alone = shared["tooltip"]
            .as_str()
            .is_some_and(|tip| !tip.contains('\n'));
        if alone && state.visible(name).is_some() {
            return;
        }
        let zoom_before = zoom(&state);
        app.click(&format!("{name}-dot"));
        app.wait_for("a closer look", |state| zoom(state) > zoom_before);
    }
}

#[test]
fn rendered_store_event_details_unfold_in_the_store_panel_and_are_saved() {
    let app = opened(Found::Stores);
    zoom_until_alone(&app, "Dragon Cards");
    app.click("pin-store-7-dot");
    let state = app.wait_for("its panel", |state| state.visible("details-1").is_some());
    assert_eq!(state.page()["panel"]["title"], "Dragon Cards");
    rest_pointer(&app);
    let (closed, below) = (app.picture(), below_details(&state));
    app.click("details-1");
    saved(&app, "open_details", &json!([1]));
    let state = app.wait_for("the details unfolded", |state| {
        state.page()["panel"]["events"][0]["details"]["summary"].is_object()
    });
    assert_eq!(
        state.page()["panel"]["events"][0]["details"]["summary"]["count"],
        "12"
    );
    let unfolded = changed_in(&closed, &app.picture(), below);
    assert!(unfolded > 3.0, "no details unfolded: {unfolded:.2} %");
    app.click("details-1");
    saved(&app, "open_details", &json!([]));
    app.wait_for("the details folded", |state| {
        state.page()["panel"]["events"][0]["details"]["open"] == false
    });
    rest_pointer(&app);
    let folded = changed_in(&closed, &app.picture(), below);
    assert!(folded < 1.0, "the details stayed open: {folded:.2} %");
    assert!(!app.errors().contains("ERROR"), "{}", app.errors());
    app.close();
}

/// `tests/ui/test_types_players_prizes.py`: a prize picture grows in the panel itself, no dialog, no browser.
#[test]
fn rendered_map_panel_prize_pictures_enlarge_in_place() {
    let app = opened(Found::Tournament);
    let thumbnail = |state: &State| {
        let names = state.names();
        let found = names
            .into_iter()
            .find(|name| name.starts_with("prizes-1-") && name.ends_with("-picture-0"));
        found.map(str::to_owned)
    };
    let state = app.wait_for("the playmat", |state| thumbnail(state).is_some());
    let small = thumbnail(&state).expect("drawn");
    app.click(&small);
    let state = app.wait_for("the playmat, big", |state| {
        state
            .names()
            .iter()
            .any(|name| name.ends_with("-stage-image"))
    });
    let big = state
        .names()
        .into_iter()
        .find(|name| name.ends_with("-stage-image"))
        .expect("drawn")
        .to_owned();
    assert!(big.starts_with("prizes-1-"), "{big}");
    let (source, _) = state.picture(&big).expect("a picture");
    assert_eq!(source, "https://img.test/playmat.webp");
    assert!(
        state.messages().is_empty() && state.links().is_empty(),
        "no dialog, nothing in the browser"
    );
    app.close();
}

/// `tests/ui/test_store_entry.py`: the entry chips of a store panel register as the Stores tab's do.
#[test]
fn rendered_the_map_panel_registers_too() {
    let app = opened(Found::StorePanel);
    app.wait_for("Ran's chip", |state| state.visible("entry-1-1").is_some());
    app.click("entry-1-1");
    let state = app.wait_for("the registration", |state| {
        state.page()["calls"] != json!([])
    });
    assert_eq!(state.page()["calls"], json!([["register", "Ran", 1]]));
    let state = app.wait_for("Ran entered", |state| {
        let chips = &state.page()["panel"]["events"][0]["entry"]["chips"];
        chips[0]["look"] == "entered" && chips[0]["busy"] == false
    });
    let chip = &state.page()["panel"]["events"][0]["entry"]["chips"][0];
    assert_eq!(chip["text"], "ran registered");
    app.close();
}

/// `tests/ui/test_views_state_and_map.py`: the corner holds the zoom buttons and "Show every pin", no home button.
#[test]
fn rendered_map_corner_has_no_home_button() {
    let app = opened(Found::Pins);
    let state = app.state();
    let corner = state
        .whole("map-camera-buttons")
        .expect("the camera buttons");
    let inside: Vec<&str> = state
        .names()
        .into_iter()
        .filter(|name| {
            let (x, y) = state.whole(name).expect("drawn").centre();
            let within = (corner.left..corner.left + corner.width).contains(&x)
                && (corner.top..corner.top + corner.height).contains(&y);
            name.starts_with("map-") && *name != "map-camera-buttons" && within
        })
        .collect();
    let mut inside = inside;
    inside.sort_unstable();
    assert_eq!(inside, ["map-show-all", "map-zoom-in", "map-zoom-out"]);
    app.close();
}
