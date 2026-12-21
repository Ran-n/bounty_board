/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.386379
+ Revised: 	2026/12/21 04:15:44.808166
*/

//! The camera: a focus, "Show every pin" and the zoom buttons move it; the chips and a refresh keep it, unmoved, where
//! it first framed every pin (`tests/ui/test_views_state_and_map.py`, `test_map_fixes.py`, `test_map_stores.py`, `test_views.py`).

use super::{
    demo::{FAR, PORTO, SOON, bordeaux_at, located, seeded, stocked},
    made_up::World,
    support::{
        SPAIN, act, camera, opened, panel, pin_texts, read, resize, tab, tap, tiles_read, told,
        zoom_map,
    },
};
use crate::actions::Chips;
use bounty_board_core::geo::Coordinates;
use bounty_board_map::{Camera, EUROPE, FOCUS_ZOOM, Ident, LONE_ZOOM, MAX_ZOOM, MIN_ZOOM, Size};
use bounty_board_settings::{Settings, SettingsRepository};
use bounty_board_stores::testing::TOWN;
use bounty_board_ui_shared::tab::MapTarget;
use gpui::TestAppContext;

fn tournament(id: i64) -> MapTarget {
    MapTarget::Tournament {
        id,
        located: true,
        address: String::new(),
    }
}

fn store(id: i64) -> MapTarget {
    MapTarget::Store {
        id,
        located: true,
        address: String::new(),
    }
}

fn near(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-6
}

#[gpui::test]
fn test_map_focus_centres_on_one_event_even_outside_the_chips(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    world
        .settings
        .update(&mut |s: &mut Settings| s.view.map.regions = Some(vec!["Europe".to_owned()]))
        .expect("saved");
    let (tab, cx) = opened(&world, cx);
    tab.update(cx, |tab, cx| tab.focus(&tournament(FAR), cx));
    read(&tab, cx);
    let (camera, moved) = camera(&tab, cx);
    assert!(moved && camera.zoom == FOCUS_ZOOM, "{camera:?}");
    assert_eq!(
        (camera.centre.latitude, camera.centre.longitude),
        (-33.87, 151.21)
    );
    assert_eq!(
        panel(&tab, cx)["tournaments"][0]["venue"],
        "Sydney, Australia"
    );
}

#[gpui::test]
fn test_show_every_pin_moves_the_live_map_to_frame_every_pin(cx: &mut TestAppContext) {
    let (tab, cx) = opened(&World::new(located(seeded()), Vec::new()), cx);
    tab.update(cx, |tab, cx| tab.focus(&tournament(FAR), cx));
    read(&tab, cx);
    resize(&tab, Size::new(1000.0, 560.0), cx);
    act(&tab, cx, |tab, cx| tab.fit_all(cx));
    let (camera, _) = camera(&tab, cx);
    assert!(
        MIN_ZOOM <= camera.zoom && camera.zoom < FOCUS_ZOOM,
        "{camera:?}"
    );
    assert!(-33.87 < camera.centre.latitude && camera.centre.latitude < 44.84);
    assert!(-8.61 < camera.centre.longitude && camera.centre.longitude < 151.21);
}

/// The zoom "Show every pin" frames at now (Python's `_framing()`).
fn framing_zoom(tab: &super::support::Shown, cx: &mut gpui::VisualTestContext) -> f64 {
    tab.read_with(cx, |tab, _| {
        Camera::framing(&tab.all_points(), tab.stage.size).zoom
    })
}

#[gpui::test]
fn test_show_every_pin_frames_tighter_on_a_bigger_map(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    resize(&tab, Size::new(600.0, 400.0), cx);
    let small = framing_zoom(&tab, cx);
    tab.update(cx, |tab, cx| tab.resized(Size::new(2400.0, 1600.0), cx));
    let big = framing_zoom(&tab, cx);
    tab.update(cx, |tab, cx| tab.resized(Size::new(0.0, 0.0), cx)); // not laid out yet: keep the last real size
    assert!(big > small);
    assert_eq!(framing_zoom(&tab, cx), big);
}

#[gpui::test]
fn test_show_every_pin_notes_the_camera_it_sends(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    act(&tab, cx, |tab, cx| tab.fit_all(cx));
    let saved = tab.read_with(cx, |tab, _| tab.choices.camera);
    assert_eq!(
        saved.map(|camera| camera.zoom),
        Some(camera(&tab, cx).0.zoom)
    );
}

#[gpui::test]
fn test_map_refresh_keeps_the_camera(cx: &mut TestAppContext) {
    let world = World::new(seeded(), Vec::new());
    let (tab, cx) = tab(&world, cx);
    let built = camera(&tab, cx);
    world.data.with(|model| model.views = located(seeded())); // background lookups found the venues
    read(&tab, cx);
    assert_eq!(camera(&tab, cx), built, "pins update in place");
    assert_eq!(told(&tab, cx)["pins"].as_array().map(Vec::len), Some(3));
}

#[gpui::test]
fn regression_a_chip_keeps_an_unmoved_camera_where_it_framed_every_pin(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), stocked()), cx);
    let framed = camera(&tab, cx);
    assert!(!framed.1, "nobody moved it");
    assert!(
        framed.0.centre.longitude > 50.0,
        "Sydney framed with Europe: {framed:?}"
    );
    act(&tab, cx, |tab, cx| {
        tab.toggle(Chips::Regions, "Oceania", cx)
    });
    assert_eq!(told(&tab, cx)["pins"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        camera(&tab, cx),
        framed,
        "the pins change, the camera stays"
    );
    act(&tab, cx, |tab, cx| tab.toggle_stores(cx));
    super::support::settle(&tab, cx);
    assert!(told(&tab, cx)["pins"].as_array().map_or(0, Vec::len) > 2);
    assert_eq!(
        camera(&tab, cx),
        framed,
        "nor do store events arriving move it"
    );
}

#[gpui::test]
fn regression_a_new_size_frames_the_pins_first_framed_not_the_chips(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    let points = tab.read_with(cx, |tab, _| tab.all_points());
    act(&tab, cx, |tab, cx| {
        tab.toggle(Chips::Regions, "Oceania", cx)
    });
    let real = Size::new(1400.0, 300.0);
    act(&tab, cx, |tab, cx| tab.resized(real, cx));
    assert_eq!(camera(&tab, cx), (Camera::framing(&points, real), false));
    zoom_map(&tab, 6.0, SPAIN, cx);
    act(&tab, cx, |tab, cx| tab.resized(Size::new(800.0, 600.0), cx));
    assert_eq!(
        camera(&tab, cx).0,
        Camera::new(Coordinates::new(SPAIN.0, SPAIN.1), 6.0),
        "a moved camera stays"
    );
}

#[gpui::test]
fn test_map_zoom_buttons_run_on_the_page_loop(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    zoom_map(&tab, 5.0, SPAIN, cx);
    act(&tab, cx, |tab, cx| tab.zoom_by(1.0, cx)); // at once, without waiting for anything
    assert_eq!(camera(&tab, cx).0.zoom, 6.0);
    act(&tab, cx, |tab, cx| tab.zoom_by(-1.0, cx));
    assert_eq!(camera(&tab, cx).0.zoom, 5.0);
}

#[gpui::test]
fn test_the_map_buttons_do_nothing_before_the_map_is_built(cx: &mut TestAppContext) {
    let (tab, cx) = opened(&World::new(located(seeded()), Vec::new()), cx);
    act(&tab, cx, |tab, cx| tab.open_cluster(&[], cx));
    tab.update(cx, |tab, cx| tab.focus(&tournament(SOON), cx));
    let (camera, moved) = camera(&tab, cx);
    assert!(!moved, "nothing read yet: the focus waits for the venues");
    assert_eq!((camera.centre, camera.zoom), (EUROPE, LONE_ZOOM));
}

#[gpui::test]
fn test_a_focus_on_nothing_shown_moves_no_camera(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    tab.update(cx, |tab, cx| tab.focus(&tournament(999), cx));
    read(&tab, cx);
    assert!(!camera(&tab, cx).1, "no target: no camera move");
}

#[gpui::test]
fn regression_focusing_after_a_saved_camera_clips_labels_to_the_focused_view(
    cx: &mut TestAppContext,
) {
    let world = World::new(located(seeded()), Vec::new());
    world
        .settings
        .update(&mut |s: &mut Settings| {
            (
                s.view.map.center_latitude,
                s.view.map.center_longitude,
                s.view.map.zoom,
            ) = (Some(-33.87), Some(151.21), Some(6.0));
        })
        .expect("saved");
    let (tab, cx) = opened(&world, cx);
    tab.update(cx, |tab, cx| tab.focus(&tournament(SOON), cx));
    read(&tab, cx);
    let (camera, _) = camera(&tab, cx);
    assert!(
        near(camera.centre.latitude, 41.15)
            && near(camera.centre.longitude, -8.61)
            && camera.zoom == FOCUS_ZOOM
    );
    assert!(pin_texts(&tab, cx).contains(&"Porto · 10 OCT".to_owned()));
}

#[gpui::test]
fn regression_focusing_on_a_built_map_clips_labels_to_where_the_camera_is_sent(
    cx: &mut TestAppContext,
) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    zoom_map(&tab, 6.0, (-33.87, 151.21), cx);
    tab.update(cx, |tab, cx| tab.focus(&tournament(SOON), cx));
    read(&tab, cx);
    let (camera, _) = camera(&tab, cx);
    assert!(near(camera.centre.latitude, 41.15) && camera.zoom == FOCUS_ZOOM);
    assert!(pin_texts(&tab, cx).contains(&"Porto · 10 OCT".to_owned()));
}

#[gpui::test]
fn test_focus_moves_the_existing_map_instead_of_rebuilding_it(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(Vec::new(), stocked()), cx);
    tab.update(cx, |tab, cx| tab.focus(&store(30), cx));
    read(&tab, cx);
    let (camera, moved) = camera(&tab, cx);
    assert!(moved && camera.centre == TOWN && camera.zoom == FOCUS_ZOOM);
    assert_eq!(panel(&tab, cx)["title"], "Hobby Port");
}

#[gpui::test]
fn test_chips_change_pins_but_keep_the_map(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(Vec::new(), stocked()), cx);
    let built = camera(&tab, cx);
    act(&tab, cx, |tab, cx| tab.toggle_stores(cx));
    super::support::settle(&tab, cx);
    assert_eq!(camera(&tab, cx), built);
    assert!(!pin_texts(&tab, cx).is_empty());
}

#[gpui::test]
fn test_venues_that_zooming_can_split_still_zoom(cx: &mut TestAppContext) {
    let (tab, cx) = tab(
        &World::new(bordeaux_at(Coordinates::new(41.17, -8.63)), Vec::new()),
        cx,
    );
    zoom_map(&tab, 2.0, SPAIN, cx);
    tap(&tab, "Porto", cx);
    assert_eq!(panel(&tab, cx), serde_json::Value::Null);
    assert!(camera(&tab, cx).0.zoom >= 3.0);
}

#[gpui::test]
fn test_venues_that_split_at_the_closest_zoom_zoom_there(cx: &mut TestAppContext) {
    let (tab, cx) = tab(
        &World::new(bordeaux_at(Coordinates::new(41.150_08, -8.61)), Vec::new()),
        cx,
    ); // ~20 px apart there
    zoom_map(&tab, MAX_ZOOM - 0.5, (PORTO.latitude, PORTO.longitude), cx);
    tap(&tab, "Porto", cx);
    assert_eq!(panel(&tab, cx), serde_json::Value::Null);
    assert_eq!(camera(&tab, cx).0.zoom, MAX_ZOOM);
}

#[gpui::test]
fn test_selecting_a_pin_never_merges_it_with_a_close_neighbour(cx: &mut TestAppContext) {
    let (x, y) = bounty_board_map::project(41.15, -8.61, 10.0);
    let (latitude, longitude) = bounty_board_map::unproject(x + 17.0, y, 10.0); // a dot apart, less than the selected dot's reach
    let (tab, cx) = tab(
        &World::new(
            bordeaux_at(Coordinates::new(latitude, longitude)),
            Vec::new(),
        ),
        cx,
    );
    zoom_map(&tab, 10.0, (41.15, -8.61), cx);
    assert_eq!(told(&tab, cx)["pins"].as_array().map(Vec::len), Some(3));
    act(&tab, cx, |tab, cx| tab.select(Some(Ident::Event(SOON)), cx));
    assert_eq!(told(&tab, cx)["pins"].as_array().map(Vec::len), Some(3));
}

#[gpui::test]
fn test_an_unchanged_camera_report_sends_nothing(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, 6.0, (43.0, -4.6), cx);
    tiles_read(&tab, cx);
    let (pins, asked) = (told(&tab, cx)["pins"].clone(), world.tiles.asked().len());
    zoom_map(&tab, 6.0, (43.0, -4.6), cx);
    zoom_map(&tab, 6.0, (43.0, -4.6), cx);
    tiles_read(&tab, cx);
    assert_eq!(told(&tab, cx)["pins"], pins);
    assert_eq!(world.tiles.asked().len(), asked, "no tile asked twice");
}
