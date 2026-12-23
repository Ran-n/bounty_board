/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:21.510860
+ Revised: 	2026/12/21 02:55:59.276287
*/

//! The tab in gpui's own test application: shown, read, moved as the window would move it, and asked what it shows.

use super::made_up::World;
use crate::MapTab;
use bounty_board_core::geo::Coordinates;
use bounty_board_map::{Camera, GUESS_VIEW, Pin, Size};
use bounty_board_ui_shared::{driver::Inspect, tab::Tab};
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use serde_json::Value;
use std::time::{Duration, Instant};

pub type Shown = Entity<MapTab>;

/// The tab on `world` in a window, in English, not read yet; the map as big as Python's tests had it.
pub fn opened<'a>(world: &World, cx: &'a mut TestAppContext) -> (Shown, &'a mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let services = world.services();
    let (tab, cx) = cx.add_window_view(|window, cx| MapTab::new(services, window, cx));
    resize(&tab, GUESS_VIEW, cx);
    (tab, cx)
}

/// The same, its data read.
pub fn tab<'a>(world: &World, cx: &'a mut TestAppContext) -> (Shown, &'a mut VisualTestContext) {
    let (tab, cx) = opened(world, cx);
    read(&tab, cx);
    (tab, cx)
}

/// The tab again on the same world, as at the next start, in the same window (not drawn: its map keeps Python's size);
/// not read yet.
pub fn restarted(world: &World, cx: &mut VisualTestContext) -> Shown {
    let services = world.services();
    cx.update(|window, cx| cx.new(|cx| MapTab::new(services, window, cx)))
}

/// Waits until `reached`: the work of other threads is not gpui's test application's to wait for.
pub fn wait(
    what: &str,
    cx: &mut VisualTestContext,
    reached: impl Fn(&mut VisualTestContext) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        if reached(cx) {
            return;
        }
        assert!(Instant::now() < deadline, "{what} never came");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Waits until what was asked for is read and shown.
pub fn settle(tab: &Shown, cx: &mut VisualTestContext) {
    wait("the map's data", cx, |cx| {
        tab.read_with(cx, |tab, _| !tab.loader.busy())
    });
}

/// Waits until no tile is on its way.
pub fn tiles_read(tab: &Shown, cx: &mut VisualTestContext) {
    wait("the tiles", cx, |cx| {
        tab.read_with(cx, |tab, _| tab.tiles.pending() == 0)
    });
}

/// Reads everything again, as the window does when the tab is shown.
pub fn read(tab: &Shown, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.refresh(cx));
    settle(tab, cx);
}

pub fn told(tab: &Shown, cx: &mut VisualTestContext) -> Value {
    cx.update(|window, cx| tab.read(cx).inspect(window, cx))
}

/// The camera at `zoom` on (`latitude`, `longitude`), as a drag or the wheel leaves it (Python's `zoom_map`).
pub fn zoom_map(
    tab: &Shown,
    zoom: f64,
    (latitude, longitude): (f64, f64),
    cx: &mut VisualTestContext,
) {
    let camera = Camera {
        centre: Coordinates::new(latitude, longitude),
        zoom,
    };
    tab.update(cx, |tab, cx| tab.move_to(camera, cx));
    cx.run_until_parked();
}

/// Where Python's `zoom_map` puts the camera when told no place.
pub const SPAIN: (f64, f64) = (40.0, -3.0);

/// The map drawn `size` big, as the window says once it is laid out.
pub fn resize(tab: &Shown, size: Size, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    tab.update(cx, |tab, _| tab.stage.size = size);
    cx.run_until_parked();
}

/// The pins as the tab lays them out now, in drawing order.
pub fn pins(tab: &Shown, cx: &mut VisualTestContext) -> Vec<Pin> {
    tab.read_with(cx, |tab, _| tab.laid_pins())
}

/// The pins' labels, sorted ("" for a pin whose label was left off).
pub fn pin_texts(tab: &Shown, cx: &mut VisualTestContext) -> Vec<String> {
    let mut texts: Vec<String> = pins(tab, cx)
        .into_iter()
        .map(|pin| pin.label.unwrap_or_default())
        .collect();
    texts.sort();
    texts
}

/// The pin whose tooltip starts with `start`.
pub fn by_tip(tab: &Shown, start: &str, cx: &mut VisualTestContext) -> Pin {
    let pins = pins(tab, cx);
    let found = pins
        .into_iter()
        .find(|pin| pin.tooltip()[0].starts_with(start));
    found.unwrap_or_else(|| panic!("no pin says {start}"))
}

/// The tooltip of `pin`, as it shows.
pub fn tip(pin: &Pin) -> String {
    pin.tooltip().join("\n")
}

/// A click on the pin whose tooltip starts with `start`.
pub fn tap(tab: &Shown, start: &str, cx: &mut VisualTestContext) {
    let pin = by_tip(tab, start, cx);
    tab.update(cx, |tab, cx| tab.tap(&pin, cx));
    cx.run_until_parked();
}

/// What the side panel shows, `null` when it is closed.
pub fn panel(tab: &Shown, cx: &mut VisualTestContext) -> Value {
    told(tab, cx)["panel"].take()
}

/// The camera now, and whether it was moved (it is remembered then).
pub fn camera(tab: &Shown, cx: &mut VisualTestContext) -> (Camera, bool) {
    tab.read_with(cx, |tab, _| (tab.camera(), tab.choices.camera.is_some()))
}

/// Does `act` on the tab, then lets what it started run.
pub fn act(
    tab: &Shown,
    cx: &mut VisualTestContext,
    act: impl FnOnce(&mut MapTab, &mut gpui::Context<MapTab>),
) {
    tab.update(cx, act);
    cx.run_until_parked();
}
