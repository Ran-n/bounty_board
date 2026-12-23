/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:33.185541
+ Revised: 	2026/12/23 15:20:57.570791
*/

//! The histories open, remembered and bounded, and a favourite that can't be saved: the ported cases of
//! `tests/ui/test_remembered_open_state.py` and `test_save_failures_and_log_privacy.py` about this tab.

use super::{
    made_up::{World, stocked},
    support::Shown,
};
use bounty_board_core::log_capture::logs;
use bounty_board_settings::{SettingsRepository, ViewState};
use bounty_board_ui_shared::tab::Tab;
use gpui::TestAppContext;
use std::sync::atomic::Ordering;

/// The histories opened on the Stores tab all closed again on the next start.
#[gpui::test]
fn regression_open_store_event_histories_are_remembered_and_bounded(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    shown.change(|tab, cx| tab.toggle_history(1, cx));
    assert_eq!(world.settings.current().view.stores.history_open, [1]);
    let lines = shown.told()["cards"]["1"]["history"].take();
    assert!(lines.to_string().contains("Entry fee: €5 → €6"), "{lines}");
    let mut again = Shown::unread(&world, cx);
    let open = again
        .tab
        .read_with(again.cx, |tab, _| tab.list.history_open.clone());
    assert_eq!(open.into_iter().collect::<Vec<_>>(), [1]);
    again.refresh();
    again.change(|tab, _| {
        tab.list.history_open.insert(9999);
    });
    let mut view = ViewState::default();
    again
        .tab
        .read_with(again.cx, |tab, _| tab.save_into(&mut view));
    assert_eq!(view.stores.history_open, [1]);
}

/// A failed favourite write raised out of the click handler unseen.
#[gpui::test]
fn regression_stores_tab_favourite_failure_is_shown(cx: &mut TestAppContext) {
    let world = World::new();
    world.data.refuse_favourites.store(true, Ordering::Relaxed);
    let mut shown = Shown::new(&world, cx);
    let (_, logged) = logs(|| shown.change(|tab, cx| tab.toggle_favourite(7, cx)));
    let messages = shown.messages();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].0, "an error: {messages:?}");
    let lines: Vec<&str> = logged
        .lines()
        .filter(|line| line.contains("a favourite store failed"))
        .collect();
    assert_eq!(lines.len(), 1, "{logged}");
    assert!(world.settings.current().stores.favourite_stores.is_empty());
}

#[gpui::test]
fn test_stores_tab_favourite_toggle_works(cx: &mut TestAppContext) {
    let world = World::new();
    let mut shown = Shown::new(&world, cx);
    shown.change(|tab, cx| tab.toggle_favourite(7, cx));
    assert_eq!(world.settings.current().stores.favourite_stores, [7]);
    assert!(shown.messages().is_empty());
}
