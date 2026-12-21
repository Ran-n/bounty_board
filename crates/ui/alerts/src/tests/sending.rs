/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:39.305790
+ Revised: 	2026/12/21 01:46:39.305790
*/

//! "Mark all read" and "Send test notification", each in the background with its button dimmed: the ported cases of
//! `tests/ui/test_alerts_view.py`, `test_background_work.py` and `test_views.py` about them.

use super::fake::Sending;
use super::made_up::{World, seeded};
use super::opened::{mark_all_read, send_test, settle, shown, tab, told};
use bounty_board_ui_shared::tab::Request;
use gpui::TestAppContext;

#[gpui::test]
fn test_marking_all_read_tells_the_shell(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, asked, cx) = tab(&world, cx);
    mark_all_read(&tab, cx);
    assert_eq!(*asked.borrow(), [Request::RefreshHeader]);
    assert_eq!(shown(cx), ["Marked 2 alerts as read."]);
}

#[gpui::test]
fn test_a_test_with_no_channel_on_says_so(cx: &mut TestAppContext) {
    let world = World::new(Vec::new());
    world.data.sends(Sending::Nowhere);
    let (tab, asked, cx) = tab(&world, cx);
    send_test(&tab, cx);
    assert_eq!(
        shown(cx),
        ["Logged, but no channel is enabled. Turn one on in Settings."]
    );
    assert_eq!(told(&tab, cx)["send_test"], true);
    assert_eq!(*asked.borrow(), [Request::RefreshHeader]);
}

#[gpui::test]
fn test_a_test_with_a_failing_channel_names_it(cx: &mut TestAppContext) {
    let world = World::new(Vec::new());
    world.data.sends(Sending::Refused("401 Unauthorized"));
    let (tab, _, cx) = tab(&world, cx);
    send_test(&tab, cx);
    let said = shown(cx);
    assert!(
        said.iter()
            .any(|text| text.contains("fake: 401 Unauthorized")),
        "{said:?}"
    );
}

#[gpui::test]
fn test_the_test_button_is_usable_again_after_an_error(cx: &mut TestAppContext) {
    let world = World::new(Vec::new());
    world.data.sends(Sending::Broken);
    let (tab, asked, cx) = tab(&world, cx);
    send_test(&tab, cx);
    assert_eq!(told(&tab, cx)["send_test"], true);
    assert_eq!(
        shown(cx),
        ["Something went wrong inside the app. The details are in the log."]
    );
    assert!(
        asked.borrow().is_empty(),
        "nothing was sent, so the header stays"
    );
}

#[gpui::test]
fn regression_the_alerts_tab_sends_its_test_off_the_ui_with_the_button_dimmed(
    cx: &mut TestAppContext,
) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    let hold = world.data.hold();
    tab.update(cx, |tab, cx| tab.send_test(cx));
    cx.run_until_parked();
    assert_eq!(told(&tab, cx)["send_test"], false);
    assert!(shown(cx).is_empty());
    world.data.release();
    drop(hold);
    settle(&tab, cx);
    assert_eq!(told(&tab, cx)["send_test"], true);
    assert_eq!(shown(cx), ["Test sent on: test"]);
}

#[gpui::test]
fn test_alerts_view_lists_and_sends_test(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    let titles = told(&tab, cx)["entries"]
        .as_array()
        .expect("the entries")
        .clone();
    assert!(titles.iter().any(|entry| {
        entry["title"]
            .as_str()
            .is_some_and(|t| t.contains("Watching 2 events"))
    }));
    send_test(&tab, cx);
    assert!(
        shown(cx)
            .iter()
            .any(|text| text.contains("Test sent on: test"))
    );
    mark_all_read(&tab, cx);
    assert_eq!(world.data.unread(), 0);
    assert_eq!(told(&tab, cx)["mark_read"], false);
}

#[gpui::test]
fn unit_a_failed_mark_says_so_and_frees_the_button(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, asked, cx) = tab(&world, cx);
    world.data.break_down();
    mark_all_read(&tab, cx);
    assert_eq!(
        told(&tab, cx)["mark_read"],
        true,
        "still unread, as read before"
    );
    assert!(
        shown(cx)
            .iter()
            .any(|text| text.starts_with("Something went wrong inside the app."))
    );
    assert!(asked.borrow().is_empty());
}
