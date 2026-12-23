/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:39:48.333805
+ Revised: 	2026/12/23 17:52:39.230134
*/

//! The map from the keyboard: one stop of Tab, the arrows from pin to pin, Enter to open, Escape back to the map.

use super::{
    demo::{located, seeded},
    made_up::World,
    support::{Shown, by_tip, camera, panel, tab, tap, zoom_map},
};
use bounty_board_core::geo::Coordinates;
use bounty_board_map::Ident;
use gpui::{TestAppContext, VisualTestContext};
use serde_json::Value;

/// Porto south-west of the middle, Bordeaux north-east of it, Sydney off the map.
const IBERIA: (f64, f64) = (43.0, -4.6);

fn shown(cx: &mut TestAppContext) -> (Shown, &mut VisualTestContext) {
    let (tab, cx) = tab(&World::new(located(seeded()), Vec::new()), cx);
    zoom_map(&tab, 6.0, IBERIA, cx);
    focus(&tab, cx);
    (tab, cx)
}

/// The map gets the keyboard, as Tab gives it.
fn focus(tab: &Shown, cx: &mut VisualTestContext) {
    tab.update_in(cx, |tab, window, _| window.focus(&tab.keyboard));
    cx.run_until_parked();
}

fn ringed(tab: &Shown, cx: &mut VisualTestContext) -> Option<Ident> {
    tab.read_with(cx, |tab, _| tab.ringed())
}

fn venue(tab: &Shown, start: &str, cx: &mut VisualTestContext) -> Option<Ident> {
    Some(by_tip(tab, start, cx).lead().ident)
}

#[gpui::test]
fn test_the_arrows_move_the_ring_between_pins_and_enter_or_space_opens_one(
    cx: &mut TestAppContext,
) {
    let (tab, cx) = shown(cx);
    let (porto, bordeaux) = (venue(&tab, "Porto", cx), venue(&tab, "Bordeaux", cx));
    assert_eq!(ringed(&tab, cx), None, "the map itself has it");
    let before = camera(&tab, cx);
    cx.simulate_keystrokes("left");
    assert_eq!(ringed(&tab, cx), porto);
    cx.simulate_keystrokes("right");
    assert_eq!(ringed(&tab, cx), bordeaux);
    assert_eq!(camera(&tab, cx), before, "the map stays where it is");
    cx.simulate_keystrokes("enter");
    let open = panel(&tab, cx);
    assert_eq!(open["tournaments"][0]["venue"], "Bordeaux, France");
    cx.simulate_keystrokes("left space");
    let open = panel(&tab, cx);
    assert_eq!(open["tournaments"][0]["venue"], "Porto, Portugal");
}

#[gpui::test]
fn test_escape_gives_the_ring_back_to_the_map_and_the_panel_stays(cx: &mut TestAppContext) {
    let (tab, cx) = shown(cx);
    cx.simulate_keystrokes("left enter escape");
    assert_eq!(ringed(&tab, cx), None);
    assert_ne!(panel(&tab, cx), Value::Null);
    cx.simulate_keystrokes("enter escape");
    assert_eq!(ringed(&tab, cx), None, "nothing to open or to leave");
}

#[gpui::test]
fn test_an_arrow_past_the_last_pin_moves_the_map_a_quarter(cx: &mut TestAppContext) {
    let (tab, cx) = shown(cx);
    cx.simulate_keystrokes("left");
    let ((before, _), size) = (camera(&tab, cx), tab.read_with(cx, |tab, _| tab.stage.size));
    cx.simulate_keystrokes("left");
    let (after, _) = camera(&tab, cx);
    assert_eq!(after, before.panned(size.width / 4.0, 0.0));
    let porto = venue(&tab, "Porto", cx);
    assert_eq!(
        ringed(&tab, cx),
        porto,
        "still on the map, it keeps the ring"
    );
    cx.simulate_keystrokes("down");
    assert_eq!(ringed(&tab, cx), porto, "moving down leaves it on the map");
}

#[gpui::test]
fn test_a_shared_pin_opens_as_a_click_on_it_does(cx: &mut TestAppContext) {
    let mut views = located(seeded());
    let porto = Coordinates::new(41.15, -8.61);
    views[1].coordinates = Some(porto);
    views[2].coordinates = Some(porto);
    views[0].coordinates = Some(porto);
    let world = World::new(views, Vec::new());
    let (clicked, cx) = tab(&world, cx);
    zoom_map(&clicked, 6.0, IBERIA, cx);
    focus(&clicked, cx);
    cx.simulate_keystrokes("left enter");
    let by_key = panel(&clicked, cx);
    assert_ne!(by_key, Value::Null, "their list");
    clicked.update(cx, |tab, cx| tab.close_chooser(cx));
    let first = clicked.read_with(cx, |tab, _| tab.laid_pins()[0].tooltip()[0].clone());
    tap(&clicked, &first, cx);
    assert_eq!(panel(&clicked, cx), by_key);
}

#[gpui::test]
fn test_keys_with_a_modifier_or_elsewhere_are_not_the_maps(cx: &mut TestAppContext) {
    let (tab, cx) = shown(cx);
    cx.simulate_keystrokes("ctrl-left a");
    assert_eq!(ringed(&tab, cx), None);
    cx.update(|window, _| window.blur());
    cx.simulate_keystrokes("left");
    assert_eq!(ringed(&tab, cx), None);
}
