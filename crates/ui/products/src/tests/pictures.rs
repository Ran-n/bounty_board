/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:32:15.888202
+ Revised: 	2026/12/20 16:31:48.947283
*/

//! Going round a product's pictures: the ported cases of `tests/ui/test_products.py` about them.

use super::{
    demo::{THREE, link, pictured},
    made_up::{Page, World},
    support::{Shown, at, back, counter, key, open, page, page_read, tab, told},
};
use crate::open_product::Zoom;
use bounty_board_core::enlarged::Turn;
use bounty_board_products::ProductDetails;
use bounty_board_settings::SettingsRepository;
use bounty_board_ui_shared::tab::Taken;
use gpui::{TestAppContext, VisualTestContext};
use serde_json::{Value, json};

/// The booster's page open, its own page (already read) holding [`THREE`].
fn three<'a>(world: &World, cx: &'a mut TestAppContext) -> (Shown, &'a mut VisualTestContext) {
    world.data.knows(&link("op18"), pictured(&THREE));
    let (tab, cx) = tab(world, cx);
    open(&tab, 1, cx);
    (tab, cx)
}

fn turn(tab: &Shown, turn: Turn, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.step(turn, cx));
}

fn zoom(tab: &Shown, zoom: Zoom, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.set_zoom(zoom, cx));
}

fn picked(world: &World) -> String {
    world
        .settings
        .current()
        .view
        .products
        .picked_picture
        .clone()
}

#[gpui::test]
fn test_next_and_previous_go_round(cx: &mut TestAppContext) {
    let (tab, cx) = three(&World::listed(), cx);
    assert_eq!(at(&tab, cx), (0, 3));
    for (expected, words) in [(1, "2 / 3"), (2, "3 / 3"), (0, "1 / 3")] {
        turn(&tab, Turn::Next, cx); // from the last back to the first
        assert_eq!(at(&tab, cx), (expected, 3));
        assert_eq!(counter(&tab, cx).as_deref(), Some(words));
    }
    turn(&tab, Turn::Previous, cx);
    assert_eq!(at(&tab, cx), (2, 3));
    assert_eq!(counter(&tab, cx).as_deref(), Some("3 / 3"));
}

#[gpui::test]
fn test_moving_saves_the_picked_picture(cx: &mut TestAppContext) {
    let world = World::listed();
    let (tab, cx) = three(&world, cx);
    turn(&tab, Turn::Next, cx);
    assert_eq!(picked(&world), THREE[1]);
}

#[gpui::test]
fn test_one_picture_has_no_navigation(cx: &mut TestAppContext) {
    let world = World::listed();
    world.data.knows(&link("eb05"), ProductDetails::default()); // the list's picture alone
    let (tab, cx) = tab(&world, cx);
    open(&tab, 4, cx);
    assert_eq!(at(&tab, cx), (0, 1));
    assert_eq!(counter(&tab, cx), None);
    assert_eq!(key(&tab, "right", cx), Taken::No);
    assert_eq!(picked(&world), "");
}

#[gpui::test]
fn test_the_arrows_appear_once_the_page_is_read(cx: &mut TestAppContext) {
    let world = World::listed();
    world.data.with(|model| {
        model.held = true;
        model
            .pages
            .insert(link("op18"), Page::Says(pictured(&THREE)));
    });
    let (tab, cx) = tab(&world, cx);
    open(&tab, 1, cx);
    assert_eq!(at(&tab, cx), (0, 1)); // the list's picture only, while the page is read
    assert_eq!(counter(&tab, cx), None);
    assert_eq!(key(&tab, "right", cx), Taken::No);
    world.data.let_go();
    page_read(&tab, cx);
    assert_eq!(at(&tab, cx), (0, 3));
    assert_eq!(counter(&tab, cx).as_deref(), Some("1 / 3"));
}

#[gpui::test]
fn test_arrow_keys_move_the_picture(cx: &mut TestAppContext) {
    let (tab, cx) = three(&World::listed(), cx);
    assert_eq!(key(&tab, "right", cx), Taken::Yes);
    assert_eq!(at(&tab, cx), (1, 3));
    assert_eq!(key(&tab, "left", cx), Taken::Yes);
    assert_eq!(key(&tab, "left", cx), Taken::Yes);
    assert_eq!(at(&tab, cx), (2, 3));
}

#[gpui::test]
fn test_arrow_keys_with_a_modifier_are_ignored(cx: &mut TestAppContext) {
    let (tab, cx) = three(&World::listed(), cx);
    for held in ["ctrl", "alt", "shift", "win"] {
        let taken = key(&tab, &format!("{held}-right"), cx);
        assert_eq!((taken, at(&tab, cx)), (Taken::No, (0, 3)), "{held}");
    }
}

#[gpui::test]
fn test_other_keys_are_left_alone(cx: &mut TestAppContext) {
    let (tab, cx) = three(&World::listed(), cx);
    for pressed in ["up", "down", "enter", "a"] {
        assert_eq!(key(&tab, pressed, cx), Taken::No, "{pressed}");
    }
    assert_eq!(at(&tab, cx), (0, 3));
}

#[gpui::test]
fn test_arrow_keys_do_nothing_on_the_list(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::listed(), cx);
    assert_eq!(key(&tab, "right", cx), Taken::No);
}

#[gpui::test]
fn test_moving_in_the_enlarged_picture_moves_the_page_too(cx: &mut TestAppContext) {
    let world = World::listed();
    let (tab, cx) = three(&world, cx);
    zoom(&tab, Zoom::Enlarged, cx);
    turn(&tab, Turn::Next, cx);
    assert_eq!(at(&tab, cx), (1, 3));
    assert_eq!(counter(&tab, cx).as_deref(), Some("2 / 3"));
    assert_eq!(page(&tab, cx)["enlarged"], true);
    assert_eq!(picked(&world), THREE[1]);
}

#[gpui::test]
fn test_closing_the_enlarged_picture_leaves_the_last_one_looked_at(cx: &mut TestAppContext) {
    let (tab, cx) = three(&World::listed(), cx);
    zoom(&tab, Zoom::Enlarged, cx);
    key(&tab, "right", cx);
    zoom(&tab, Zoom::Small, cx);
    assert_eq!(page(&tab, cx)["enlarged"], false);
    assert_eq!(at(&tab, cx), (1, 3));
}

#[gpui::test]
fn test_keys_move_the_enlarged_picture_once(cx: &mut TestAppContext) {
    let (tab, cx) = three(&World::listed(), cx);
    zoom(&tab, Zoom::Enlarged, cx);
    assert_eq!(key(&tab, "right", cx), Taken::Yes);
    assert_eq!(at(&tab, cx), (1, 3)); // one step, not two
}

#[gpui::test]
fn test_a_zoom_click_after_the_product_closed_does_nothing(cx: &mut TestAppContext) {
    let (tab, cx) = three(&World::listed(), cx);
    back(&tab, cx);
    zoom(&tab, Zoom::Enlarged, cx); // the click on the old page, arriving after it
    assert_eq!(told(&tab, cx)["page"], Value::Null);
    tab.read_with(cx, |tab, _| assert_eq!(tab.open.zoom(), Zoom::Small));
}

/// Another product starts small, and so does the same one opened again.
#[gpui::test]
fn unit_an_opened_page_starts_with_its_picture_small(cx: &mut TestAppContext) {
    let (tab, cx) = three(&World::listed(), cx);
    zoom(&tab, Zoom::Enlarged, cx);
    back(&tab, cx);
    open(&tab, 1, cx);
    assert_eq!(page(&tab, cx)["enlarged"], json!(false));
}
