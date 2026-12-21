/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:21.294944
+ Revised: 	2026/12/21 02:55:59.193218
*/

//! What the Map tab remembers between runs: the camera, the open panel and its parts, and a shared pin's list
//! (`tests/ui/test_remembered_open_state.py`, `test_map_fixes.py`).

use super::{
    demo::{BORDEAUX, FAR, LATER, PORTO, SOON, bordeaux_at, located, seeded},
    made_up::World,
    support::{Shown, act, camera, opened, panel, read, restarted, tab, tap, zoom_map},
};
use crate::actions::Chips;
use bounty_board_core::geo::Coordinates;
use bounty_board_map::{Camera, FOCUS_ZOOM, Ident, MAX_ZOOM};
use bounty_board_settings::SettingsRepository;
use bounty_board_ui_shared::tab::{MapTarget, Tab};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::Value;

/// Bordeaux's venue 15 px from Porto's at the closest zoom.
const BESIDE_PORTO: Coordinates = Coordinates {
    latitude: 41.150_06,
    longitude: -8.61,
};

/// What the window does at quit: the tab's state into the settings.
fn quit(world: &World, tab: &Shown, cx: &mut VisualTestContext) {
    let tab = tab.read_with(cx, |tab, _| {
        let mut view = world.settings.current().view.clone();
        tab.save_into(&mut view);
        view
    });
    world
        .settings
        .update(&mut |settings| settings.view.clone_from(&tab))
        .expect("settings that save");
}

#[gpui::test]
fn regression_the_map_camera_and_open_panel_are_remembered(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    let (tab, cx) = tab(&world, cx);
    act(&tab, cx, |tab, cx| tab.select(Some(Ident::Event(SOON)), cx));
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.toggle_prizes(SOON, cx));
    zoom_map(&tab, 7.5, (41.0, -8.0), cx);
    quit(&world, &tab, cx);
    let saved = world.settings.current().view.map.clone();
    assert_eq!(
        (saved.center_latitude, saved.center_longitude, saved.zoom),
        (Some(41.0), Some(-8.0), Some(7.5))
    );
    assert_eq!(
        (saved.selected, saved.prizes_open),
        (Some(SOON), vec![SOON])
    );
    let again = restarted(&world, cx);
    read(&again, cx);
    assert_eq!(
        again.read_with(cx, |tab, _| tab.choices.selected),
        Some(SOON)
    );
    assert_ne!(panel(&again, cx), Value::Null);
    let (shown, moved) = camera(&again, cx);
    assert!(moved, "no framing of every pin");
    assert_eq!(shown, Camera::new(Coordinates::new(41.0, -8.0), 7.5));
}

#[gpui::test]
fn test_without_a_saved_camera_the_map_frames_every_pin(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    let (shown, moved) = camera(&tab, cx);
    let (points, size) = tab.read_with(cx, |tab, _| (tab.all_points(), tab.stage.size));
    assert_eq!((shown, moved), (Camera::framing(&points, size), false));
}

#[gpui::test]
fn test_a_focused_event_wins_over_the_saved_camera(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    let (first, cx) = tab(&world, cx);
    zoom_map(&first, 7.5, (41.0, -8.0), cx);
    quit(&world, &first, cx);
    let view = restarted(&world, cx);
    let target = MapTarget::Tournament {
        id: LATER,
        located: true,
        address: String::new(),
    };
    view.update(cx, |tab, cx| tab.focus(&target, cx));
    read(&view, cx);
    let (shown, _) = camera(&view, cx);
    assert_eq!(shown, Camera::new(BORDEAUX, FOCUS_ZOOM));
}

#[gpui::test]
fn regression_an_open_panel_of_a_tournament_that_is_gone_is_not_restored(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    world
        .settings
        .update(&mut |settings| settings.view.map.selected = Some(9999))
        .expect("settings that save");
    let (tab, cx) = tab(&world, cx);
    assert_eq!(tab.read_with(cx, |tab, _| tab.choices.selected), None);
    assert_eq!(panel(&tab, cx), Value::Null);
}

#[gpui::test]
fn regression_open_panels_of_a_region_hidden_by_a_chip_are_still_remembered(
    cx: &mut TestAppContext,
) {
    let world = World::new(located(seeded()), Vec::new());
    let (tab, cx) = tab(&world, cx);
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.toggle_prizes(FAR, cx));
    panels.update(cx, |panels, cx| panels.show_players(FAR, cx));
    act(&tab, cx, |tab, cx| {
        tab.toggle(Chips::Regions, "Oceania", cx)
    });
    let saved = world.settings.current().view.map.clone();
    assert_eq!(saved.regions, Some(vec!["Europe".to_owned()]));
    assert!(saved.prizes_open.contains(&FAR) && saved.players_open.contains(&FAR));
}

#[gpui::test]
fn test_open_panels_of_deleted_regionals_are_dropped(cx: &mut TestAppContext) {
    let world = World::new(seeded(), Vec::new());
    let (tab, cx) = tab(&world, cx);
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.toggle_prizes(999_999, cx));
    cx.run_until_parked();
    quit(&world, &tab, cx);
    assert!(
        !world
            .settings
            .current()
            .view
            .map
            .prizes_open
            .contains(&999_999)
    );
}

#[gpui::test]
fn regression_the_shared_spot_list_is_remembered_between_runs(cx: &mut TestAppContext) {
    let world = World::new(bordeaux_at(BESIDE_PORTO), Vec::new());
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, MAX_ZOOM, (PORTO.latitude, PORTO.longitude), cx);
    tap(&tab, "Porto", cx);
    quit(&world, &tab, cx);
    let saved = world.settings.current().view.map.clone();
    let mut shared = saved.shared_events.clone();
    shared.sort_unstable();
    assert_eq!(
        (shared, saved.shared_stores),
        (vec![SOON, LATER], Vec::new())
    );
    let again = restarted(&world, cx);
    read(&again, cx);
    assert_eq!(panel(&again, cx)["title"], "2 venues at this spot");
}

#[gpui::test]
fn test_a_saved_shared_spot_list_waits_for_the_pins_and_closing_it_saves_none(
    cx: &mut TestAppContext,
) {
    let world = World::new(bordeaux_at(BESIDE_PORTO), Vec::new());
    world
        .settings
        .update(&mut |settings| settings.view.map.shared_events = vec![SOON, LATER])
        .expect("settings that save");
    let (tab, cx) = opened(&world, cx); // before the pins are read: kept
    let kept = tab.read_with(cx, |tab, _| tab.choices.chooser.clone());
    assert_eq!(kept, Some(vec![Ident::Event(SOON), Ident::Event(LATER)]));
    read(&tab, cx);
    act(&tab, cx, |tab, cx| tab.close_chooser(cx));
    quit(&world, &tab, cx);
    assert!(world.settings.current().view.map.shared_events.is_empty());
}

#[gpui::test]
fn test_a_saved_shared_spot_list_of_stores_is_restored_as_stores(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    world
        .settings
        .update(&mut |settings| settings.view.map.shared_stores = vec![7, 8])
        .expect("settings that save");
    let (tab, cx) = opened(&world, cx);
    let kept = tab.read_with(cx, |tab, _| tab.choices.chooser.clone());
    assert_eq!(kept, Some(vec![Ident::Store(7), Ident::Store(8)]));
    quit(&world, &tab, cx);
    assert_eq!(world.settings.current().view.map.shared_stores, [7, 8]);
}
