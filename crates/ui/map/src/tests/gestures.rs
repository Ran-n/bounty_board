/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:37:05.340471
+ Revised: 	2026/12/22 15:37:05.340471
*/

//! The map moved and clicked with the pointer on a real window: a drag pans it, the wheel and a double click zoom it,
//! a click sets home while picking (and a drag doesn't), and home sits under the venue pins.

use super::{
    pages::Found,
    rendered::{opened, zoom},
};
use bounty_board_core::geo::Coordinates;
use bounty_board_map::{Camera, Size};
use bounty_board_ui_shared::harness::{Notches, State};
use serde_json::Value;

/// The camera the page says it has.
fn camera(state: &State) -> Camera {
    let at = |part: usize| state.page()["camera"][part].as_f64().expect("a camera");
    Camera {
        centre: Coordinates::new(at(0), at(1)),
        zoom: at(2),
    }
}

/// A point of the map well away from every pin: its middle, a little down, on a whole pixel, as a click lands.
fn open_ground(state: &State) -> (f64, f64) {
    let (x, y) = state.visible("map-stage").expect("the map").centre();
    (x.round(), (y + 40.0).round())
}

/// Where on the map `at`, in the window, is, as the camera of `state` sees it.
fn place_at(state: &State, (x, y): (f64, f64)) -> Coordinates {
    let stage = state.visible("map-stage").expect("the map");
    let size = state.page()["size"].as_array().expect("a size").clone();
    let size = Size::new(
        size[0].as_f64().expect("a width"),
        size[1].as_f64().expect("a height"),
    );
    camera(state).place_at(size, (x - stage.left, y - stage.top))
}

fn home(state: &State) -> Value {
    state.page()["saved"]["home"].clone()
}

#[test]
fn rendered_dragging_the_map_pans_it() {
    let app = opened(Found::Pins);
    let state = app.state();
    let (before, (x, y)) = (camera(&state), open_ground(&state));
    app.drag((x, y), (x - 120.0, y - 60.0));
    let state = app.wait_for("the map panned", |state| state.page()["moved"] == true);
    let after = camera(&state);
    assert!(
        (after.zoom - before.zoom).abs() < 1e-9,
        "a drag doesn't zoom"
    );
    assert!(
        after.centre.longitude > before.centre.longitude,
        "dragged left: the map looks further east"
    );
    assert!(
        after.centre.latitude < before.centre.latitude,
        "dragged up: the map looks further south"
    );
    assert!(state.page()["panel"].is_null(), "a drag is no click");
    app.close();
}

#[test]
fn rendered_the_wheel_zooms_the_map() {
    let app = opened(Found::Pins);
    let before = zoom(&app.state());
    app.wheel("map-stage", Notches::Up(1));
    app.wait_for("closer", |state| zoom(state) > before);
    app.wheel("map-stage", Notches::Down(2));
    app.wait_for("farther", |state| zoom(state) < before);
    app.close();
}

#[test]
fn rendered_a_double_click_zooms_in_there() {
    let app = opened(Found::Pins);
    let state = app.state();
    let (before, at) = (zoom(&state), open_ground(&state));
    let under = place_at(&state, at);
    app.double_click(at);
    let state = app.wait_for("a level closer", |state| {
        (zoom(state) - (before + 1.0)).abs() < 1e-9
    });
    let still = place_at(&state, at);
    assert!(
        (still.latitude - under.latitude).abs() < 1e-3
            && (still.longitude - under.longitude).abs() < 1e-3,
        "the place under the pointer stays under it: {under:?}, {still:?}"
    );
    app.close();
}

/// Picking home: a click on the map itself sets it where the click was, and the store events around it are searched.
#[test]
fn rendered_a_click_on_the_map_sets_home_while_picking() {
    let app = opened(Found::Picking);
    let state = app.wait_for("the cancel button", |state| {
        state.visible("map-cancel-pick").is_some()
    });
    assert!(
        state.page()["status"]
            .as_str()
            .expect("a status")
            .starts_with("Click the map")
    );
    let at = open_ground(&state);
    let expected = place_at(&state, at);
    app.click_at(at);
    let state = app.wait_for("home set", |state| state.page()["picking"] == false);
    let set = home(&state);
    let (latitude, longitude) = (set[0].as_f64().expect("set"), set[1].as_f64().expect("set"));
    assert!(
        (latitude - expected.latitude).abs() < 1e-5
            && (longitude - expected.longitude).abs() < 1e-5,
        "{set} where the click was, {expected:?}"
    );
    assert_eq!(state.page()["searches"], 1);
    assert!(state.whole("map-cancel-pick").is_none());
    app.close();
}

#[test]
fn rendered_a_drag_while_picking_sets_no_home() {
    let app = opened(Found::Picking);
    let state = app.wait_for("the cancel button", |state| {
        state.visible("map-cancel-pick").is_some()
    });
    let (before, (x, y)) = (home(&state), open_ground(&state));
    app.drag((x, y), (x + 150.0, y));
    let state = app.wait_for("the map panned", |state| state.page()["moved"] == true);
    assert_eq!(
        (home(&state), &state.page()["picking"]),
        (before, &Value::Bool(true))
    );
    app.close();
}

/// `tests/ui/test_views_state_and_map.py`'s `test_map_home_pin`: home is drawn under the venue pins, so the pointer on
/// Porto's dot, which home's pin overlaps, hints Porto's venues, not home.
#[test]
fn rendered_map_home_pin() {
    let app = opened(Found::Pins);
    let state = app.state();
    let (porto, home) = (
        state.visible("pin-event-1-dot").expect("Porto"),
        state.visible("map-home").expect("home"),
    );
    let (x, y) = porto.centre();
    assert!(
        x > home.left && x < home.left + home.width && y > home.top && y < home.top + home.height,
        "Porto's dot is on home's pin"
    );
    app.hover("pin-event-1-dot");
    let state = app.wait_for("the hint", |state| !state.hints().is_empty());
    // Home's pin under the dot is not under the pointer: its hint never comes, before or after Porto's.
    assert!(
        state.hints().iter().all(|hint| hint.starts_with("Porto")),
        "{:?}",
        state.hints()
    );
    app.close();
}
