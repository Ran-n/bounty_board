/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.446542
+ Revised: 	2026/12/23 17:04:53.259044
*/

//! A write that fails, tiles that don't come, and the theme the tiles follow
//! (`tests/ui/test_save_failures_and_log_privacy.py`, `test_views_state_and_map.py`).

use super::{
    demo::{SOON, located, seeded, stocked},
    made_up::World,
    support::{Shown, act, tab, tiles_read, told},
};
use crate::actions::Chips;
use bounty_board_core::log_capture::logs;
use bounty_board_map::{Ident, Shade, TileError, TileLayer};
use bounty_board_ui_shared::{
    messages::{Kind, messages},
    theme::{Brightness, activate},
};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::json;

fn failures_shown(cx: &mut VisualTestContext) -> usize {
    cx.update(|_, cx| {
        let messages = messages(cx).read(cx);
        let texts = messages.texts().into_iter();
        texts.filter(|(kind, _)| *kind == Kind::Failure).count()
    })
}

/// The shades of the tiles asked for since `from`.
fn shades(world: &World, from: usize) -> Vec<Shade> {
    let asked = world.tiles.asked();
    let mut shades: Vec<Shade> = asked[from..]
        .iter()
        .map(|key| match key.layer {
            TileLayer::Base(shade) | TileLayer::Reference(shade) => shade,
        })
        .collect();
    shades.dedup();
    shades
}

fn theme(id: &str, cx: &mut VisualTestContext) {
    cx.update(|_, cx| activate(id, Brightness::Dark, cx));
    cx.run_until_parked();
}

/// What a test does to the tab.
type Handler = fn(&Shown, &mut VisualTestContext);

/// Every handler that saves the map's state, after the settings were locked.
fn handlers() -> [(&'static str, Handler); 5] {
    [
        ("select", |tab, cx| {
            act(tab, cx, |tab, cx| tab.select(None, cx))
        }),
        ("select-store", |tab, cx| {
            act(tab, cx, |tab, cx| tab.select(Some(Ident::Store(7)), cx))
        }),
        ("filters", |tab, cx| {
            act(tab, cx, |tab, cx| tab.toggle(Chips::Regions, "Oceania", cx))
        }),
        ("prizes", |tab, cx| {
            let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
            panels.update(cx, |panels, cx| panels.toggle_prizes(SOON, cx));
            cx.run_until_parked();
        }),
        ("players", |tab, cx| {
            let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
            panels.update(cx, |panels, cx| panels.show_players(SOON, cx));
            cx.run_until_parked();
        }),
    ]
}

/// Python's parametrized `test_map_handlers_survive_a_failed_settings_write`, one window per handler. A handler that
/// changes nothing writes nothing here, so the "select" case first opens a panel to close.
#[gpui::test]
fn regression_map_handlers_survive_a_failed_settings_write(cx: &mut TestAppContext) {
    for (name, handler) in handlers() {
        let world = World::new(located(seeded()), stocked());
        let (tab, cx) = tab(&world, cx);
        act(&tab, cx, |tab, cx| tab.select(Some(Ident::Event(SOON)), cx));
        world.lock_settings();
        let ((), logged) = logs(|| handler(&tab, cx));
        assert_eq!(failures_shown(cx), 1, "{name}");
        assert!(
            logged.contains("could not save the settings"),
            "{name}: {logged}"
        );
        cx.update(|window, _| window.remove_window());
    }
}

#[gpui::test]
fn regression_map_favourite_toggle_failure_is_shown(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), stocked());
    let (tab, cx) = tab(&world, cx);
    world.lock_settings();
    let ((), logged) = logs(|| act(&tab, cx, |tab, cx| tab.toggle_favourite(7, cx)));
    assert_eq!(failures_shown(cx), 1);
    let lines: Vec<&str> = logged
        .lines()
        .filter(|line| line.contains("favourite store"))
        .collect();
    assert_eq!(lines.len(), 1, "{logged}");
}

#[gpui::test]
fn regression_switching_between_two_dark_palettes_rebuilds_the_map(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    world.tiles.fail();
    let (tab, cx) = tab(&world, cx);
    theme("gruvbox_dark", cx);
    tiles_read(&tab, cx);
    assert_eq!(told(&tab, cx)["tiles_note"], true);
    let asked = world.tiles.asked().len();
    cx.run_until_parked();
    assert_eq!(
        world.tiles.asked().len(),
        asked,
        "same palette: kept (no tile is read again)"
    );
    world.tiles.recover();
    theme("nord", cx); // dark too
    tiles_read(&tab, cx);
    assert!(
        world.tiles.asked().len() > asked,
        "the failed tiles are tried again"
    );
    assert_eq!(told(&tab, cx)["tiles_note"], false);
    theme("gruvbox", cx);
}

#[gpui::test]
fn test_map_tiles_follow_the_theme_and_credits_hide_behind_a_button(cx: &mut TestAppContext) {
    let world = World::new(Vec::new(), Vec::new());
    let (tab, cx) = tab(&world, cx);
    theme("gruvbox_light", cx);
    tiles_read(&tab, cx);
    let light = world.tiles.asked().len();
    assert_eq!(told(&tab, cx)["credits"], false, "the credits behind ⓘ");
    act(&tab, cx, |tab, cx| tab.toggle_credits(cx));
    assert_eq!(told(&tab, cx)["credits"], true);
    let tiles = told(&tab, cx)["tiles"].take();
    assert_eq!(
        (&tiles["shade"], &tiles["drawn"]),
        (&json!("light"), &tiles["in_view"])
    );
    assert!(shades(&world, 0).contains(&Shade::Light));
    theme("gruvbox_dark", cx);
    tiles_read(&tab, cx);
    let tiles = told(&tab, cx)["tiles"].take();
    assert_eq!(
        (&tiles["shade"], &tiles["drawn"]),
        (&json!("dark"), &tiles["in_view"])
    );
    assert!(
        shades(&world, light)
            .iter()
            .all(|shade| *shade == Shade::Dark),
        "no light tile asked since"
    );
    theme("gruvbox", cx);
}

/// Tiles asked for before panning back failed late, and the note stayed over a map drawn whole.
#[gpui::test]
fn regression_a_tile_out_of_sight_that_fails_shows_no_note(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    let (tab, cx) = tab(&world, cx);
    tiles_read(&tab, cx);
    let mut away = world.tiles.asked()[0];
    away.x += 1000;
    let gone = || Err(TileError::Unavailable("made-up outage".to_owned()));
    act(&tab, cx, |tab, cx| tab.tiles.arrived(away, gone(), cx));
    assert_eq!(told(&tab, cx)["tiles_note"], false);
}
