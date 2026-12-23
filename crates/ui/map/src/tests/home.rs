/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.481732
+ Revised: 	2026/12/21 03:14:33.997704
*/

//! Home on the map: its pin, the labels kept clear of it, picking it by a click and what a pick saves, searches and
//! says (`tests/ui/test_views_state_and_map.py`, `test_map_fixes.py`, `test_save_failures_and_log_privacy.py`,
//! `test_views.py`).

use super::{
    demo::{PORTO, located, seeded},
    made_up::World,
    support::{SPAIN, Shown, act, by_tip, camera, opened, read, tab, told, zoom_map},
};
use crate::actions::Chips;
use bounty_board_core::{geo::Coordinates, log_capture::logs_at};
use bounty_board_map::Side;
use bounty_board_settings::SettingsRepository;
use bounty_board_ui_shared::messages::{Kind, messages};
use gpui::{TestAppContext, VisualTestContext, point, px};

/// Where Python's tests click to pick home.
/// (A click is in f32 pixels: what it sets is within 1e-5 degrees of it.)
const PICKED: Coordinates = Coordinates {
    latitude: 42.43,
    longitude: -8.64,
};

fn set_home(world: &World, label: &str, (latitude, longitude): (f64, f64)) {
    world
        .settings
        .update(&mut |settings| {
            settings.home.label = label.to_owned();
            (settings.home.latitude, settings.home.longitude) = (Some(latitude), Some(longitude));
        })
        .expect("settings that save");
}

/// A click on the map at `place`, in the window, as the stage hands it on.
fn click_at(tab: &Shown, place: Coordinates, cx: &mut VisualTestContext) {
    let (camera, _) = camera(tab, cx);
    let (size, origin) = tab.read_with(cx, |tab, _| (tab.stage.size, tab.stage.place.get().origin));
    let (x, y) = camera.screen_of(size, place);
    #[expect(clippy::cast_possible_truncation, reason = "a point on the map")]
    let at = origin + point(px(x as f32), px(y as f32));
    act(tab, cx, |tab, cx| tab.map_clicked(at, cx));
}

fn status(tab: &Shown, cx: &mut VisualTestContext) -> String {
    told(tab, cx)["status"]
        .as_str()
        .expect("a status")
        .to_owned()
}

fn picking(tab: &Shown, cx: &mut VisualTestContext) -> bool {
    told(tab, cx)["picking"] == true
}

/// The messages shown, with their kind.
fn shown(cx: &mut VisualTestContext) -> Vec<(Kind, String)> {
    cx.update(|_, cx| {
        let messages = messages(cx).read(cx);
        let texts = messages.texts().into_iter();
        texts.map(|(kind, text)| (kind, text.to_owned())).collect()
    })
}

/// Fails unless (`latitude`, `longitude`) is where [`PICKED`] was clicked.
fn assert_at_picked((latitude, longitude): (f64, f64)) {
    assert!(
        (latitude - PICKED.latitude).abs() < 1e-5 && (longitude - PICKED.longitude).abs() < 1e-5,
        "{latitude}, {longitude} is not where the click was"
    );
}

fn home_at(world: &World) -> Option<(f64, f64)> {
    let home = world.settings.current().home.clone();
    home.latitude.zip(home.longitude)
}

#[gpui::test]
fn test_map_home_pin(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    set_home(&world, "Vigo", (42.24, -8.72));
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, 6.0, SPAIN, cx);
    assert_eq!(told(&tab, cx)["home"]["tooltip"], "Home: Vigo");
    // The venue pins drawn above home: `gestures::rendered_map_home_pin`, on a real window.
}

#[gpui::test]
fn test_map_labels_keep_clear_of_home(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, 6.0, (PORTO.latitude, PORTO.longitude), cx);
    assert_eq!(by_tip(&tab, "Porto", cx).side, Side::Right);
    set_home(&world, "Gondomar", (41.15, -8.4)); // just east of Porto, under its label
    read(&tab, cx);
    assert_eq!(
        by_tip(&tab, "Porto", cx).side,
        Side::Left,
        "moved left, off home"
    );
    assert_eq!(told(&tab, cx)["home"]["tooltip"], "Home: Gondomar");
}

#[gpui::test]
fn test_map_pick_home_by_clicking(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    let (tab, cx) = tab(&world, cx);
    click_at(&tab, PICKED, cx); // not picking: clicks on the map do nothing
    assert_eq!((home_at(&world), picking(&tab, cx)), (None, false));
    let ((), logged) = logs_at(tracing::Level::INFO, || {
        act(&tab, cx, |tab, cx| tab.pick_home(cx));
        read(&tab, cx);
        assert!(status(&tab, cx).starts_with("Click the map") && picking(&tab, cx));
        click_at(&tab, PICKED, cx);
    });
    assert_at_picked(home_at(&world).expect("home set"));
    assert!(world.settings.current().home.label.starts_with("Map point"));
    assert!(!picking(&tab, cx) && !status(&tab, cx).starts_with("Click the map"));
    zoom_map(&tab, 6.0, SPAIN, cx);
    let at = told(&tab, cx)["home"]["at"].clone();
    assert_at_picked((
        at[0].as_f64().expect("home's pin"),
        at[1].as_f64().expect("home's pin"),
    ));
    assert_eq!(
        world.data.with(|model| model.searches),
        1,
        "only the stores are searched again"
    );
    assert_eq!(
        shown(cx),
        [(
            Kind::Done,
            "Home set here. Distances and store events now start from this point.".to_owned()
        )]
    );
    assert!(logged.contains("home pick on the map started"), "{logged}");
    assert!(
        logged.contains("home location picked on the map"),
        "{logged}"
    );
}

#[gpui::test]
fn test_map_pick_home_can_be_cancelled(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    let (tab, cx) = opened(&world, cx);
    act(&tab, cx, |tab, cx| tab.pick_home(cx));
    read(&tab, cx);
    act(&tab, cx, |tab, cx| tab.stop_picking(cx)); // Cancel
    click_at(&tab, Coordinates::new(1.0, 2.0), cx);
    assert_eq!((home_at(&world), picking(&tab, cx)), (None, false));
    assert!(!status(&tab, cx).starts_with("Click the map"));
}

#[gpui::test]
fn test_map_picking_survives_other_clicks(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    let (tab, cx) = opened(&world, cx);
    act(&tab, cx, |tab, cx| tab.pick_home(cx));
    read(&tab, cx);
    act(&tab, cx, |tab, cx| tab.toggle_stores(cx));
    act(&tab, cx, |tab, cx| tab.toggle(Chips::Regions, "*", cx));
    read(&tab, cx);
    assert!(picking(&tab, cx) && status(&tab, cx).starts_with("Click the map"));
}

#[gpui::test]
fn regression_picking_home_on_the_map_searches_only_the_stores(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    let (tab, cx) = tab(&world, cx);
    act(&tab, cx, |tab, cx| tab.pick_home(cx));
    click_at(&tab, PICKED, cx);
    // The tab's data can only search the stores: `MapData` has no way to start a whole site check.
    assert_eq!(world.data.with(|model| model.searches), 1);
}

#[gpui::test]
fn test_picking_home_with_store_events_off_searches_nothing(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    world
        .settings
        .update(&mut |settings| settings.stores.enabled = false)
        .expect("settings that save");
    let (tab, cx) = tab(&world, cx);
    act(&tab, cx, |tab, cx| tab.pick_home(cx));
    click_at(&tab, PICKED, cx);
    assert!(home_at(&world).is_some());
    assert_eq!(world.data.with(|model| model.searches), 0);
}

#[gpui::test]
fn test_a_failed_home_save_still_ends_picking_and_says_so(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    let (tab, cx) = tab(&world, cx);
    act(&tab, cx, |tab, cx| tab.pick_home(cx));
    world.lock_settings();
    let ((), logged) = logs_at(tracing::Level::ERROR, || click_at(&tab, PICKED, cx));
    assert!(!picking(&tab, cx));
    let told = shown(cx);
    assert!(matches!(told.as_slice(), [(Kind::Failure, _)]), "{told:?}");
    assert_eq!(world.data.with(|model| model.searches), 0);
    let errors: Vec<&str> = logged
        .lines()
        .filter(|line| line.contains("bounty_board::map"))
        .collect();
    assert_eq!(errors.len(), 1, "{logged}");
}

#[gpui::test]
fn test_a_home_save_that_works_still_confirms(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    let (tab, cx) = tab(&world, cx);
    act(&tab, cx, |tab, cx| tab.pick_home(cx));
    click_at(&tab, PICKED, cx);
    assert!(!picking(&tab, cx));
    assert_at_picked(home_at(&world).expect("home set"));
    assert_eq!(shown(cx).len(), 1);
}

#[gpui::test]
fn test_map_frames_all_pins_and_home(cx: &mut TestAppContext) {
    let mut views = seeded();
    views.truncate(2);
    let world = World::new(located(views), Vec::new());
    set_home(&world, "Madrid", (40.42, -3.70));
    let (tab, cx) = tab(&world, cx);
    let points = tab.read_with(cx, |tab, _| tab.all_points());
    assert_eq!(points.len(), 3);
    let (shown, moved) = camera(&tab, cx);
    let size = tab.read_with(cx, |tab, _| tab.stage.size);
    assert!(!moved);
    assert_eq!(shown, bounty_board_map::Camera::framing(&points, size));
}

#[gpui::test]
fn test_map_shows_every_region_and_counts_unlocated(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(seeded(), Vec::new()), cx);
    let status = status(&tab, cx);
    assert!(status.contains("3 not located yet"), "{status}"); // Oceania too: the map ignores followed regions
}

#[gpui::test]
fn test_map_without_pins_has_no_camera_fit(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(Vec::new(), Vec::new()), cx);
    assert!(tab.read_with(cx, |tab, _| tab.all_points()).is_empty());
    let (shown, _) = camera(&tab, cx);
    assert_eq!(
        (shown.centre, shown.zoom),
        (bounty_board_map::EUROPE, bounty_board_map::LONE_ZOOM)
    );
}
