/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.484295
+ Revised: 	2026/12/21 02:15:10.484295
*/

//! What the tab shows while it reads: the ported Tournaments cases of `tests/ui/test_loader.py`.

use super::made_up::{World, seeded};
use super::opened::{settle, told, unread};
use bounty_board_core::log_capture::logs;
use bounty_board_ui_shared::tab::Tab;
use gpui::TestAppContext;

#[gpui::test]
fn test_the_first_paint_shows_loading_and_the_next_one_keeps_the_content(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = unread(&world, cx);
    assert_eq!(told(&tab, cx)["loaded"], false);
    let hold = world.data.hold();
    tab.update(cx, |tab, cx| tab.refresh(cx));
    cx.run_until_parked();
    assert_eq!(told(&tab, cx)["loaded"], false);
    hold.set();
    settle(&tab, cx, |told| told["loaded"] == true);
}

#[gpui::test]
fn test_a_refresh_keeps_what_is_shown_until_the_new_read_arrives(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = unread(&world, cx);
    tab.update(cx, |tab, cx| tab.refresh(cx));
    settle(&tab, cx, |told| told["loaded"] == true);
    let before = told(&tab, cx);
    let hold = world.data.hold();
    tab.update(cx, |tab, cx| tab.refresh(cx));
    cx.run_until_parked();
    assert_eq!(told(&tab, cx), before);
    hold.set();
    settle(&tab, cx, |_| true);
    assert_eq!(told(&tab, cx), before);
}

#[gpui::test]
fn test_the_handler_returns_before_the_read_happens(cx: &mut TestAppContext) {
    let world = World::new(Vec::new());
    let (tab, _, cx) = unread(&world, cx);
    let hold = world.data.hold();
    tab.update(cx, |tab, cx| tab.refresh(cx));
    assert_eq!(world.data.reads(), 0, "refresh only asks");
    hold.set();
    settle(&tab, cx, |told| told["loaded"] == true);
    assert_eq!(world.data.reads(), 1);
}

#[gpui::test]
fn unit_a_failed_read_is_told_and_leaves_the_cards(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = unread(&world, cx);
    tab.update(cx, |tab, cx| tab.refresh(cx));
    settle(&tab, cx, |told| told["loaded"] == true);
    let before = told(&tab, cx)["months"].take();
    world.data.break_down();
    let ((), log) = logs(|| {
        tab.update(cx, |tab, cx| tab.refresh(cx));
        settle(&tab, cx, |_| true);
    });
    assert!(log.contains("reading the tournaments failed"), "{log}");
    assert_eq!(told(&tab, cx)["months"], before);
    assert_eq!(
        super::opened::shown(cx),
        ["Something went wrong inside the app. The details are in the log."]
    );
}
