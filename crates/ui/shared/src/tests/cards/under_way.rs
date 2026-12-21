/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:37.268976
+ Revised: 	2026/12/20 15:29:37.268976
*/

//! While TCG+ or the vault has not answered yet: the window goes on, the chip waits, and a click goes unheard.

use super::{
    entering::call,
    made_up::{ANA, RAN, World},
    shown::{Log, Shown},
};
use crate::tests::{told, until};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::SecretVaultError;
use gpui::TestAppContext;
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};
use tracing::Level;

#[gpui::test]
fn test_the_window_stays_responsive_while_tcg_plus_answers(cx: &mut TestAppContext) {
    let world = World::both();
    let go = world.hold();
    let mut shown = Shown::new(world, cx);
    shown.press("entry-1-1");
    assert_eq!(shown.world.calls(), [], "not asked from the click itself");
    let ran = shown.chip(1, RAN);
    assert!(ran["busy"] == true && ran["text"] == "ran…", "{ran}");
    go.set();
    shown.settle();
    assert_eq!(shown.world.calls(), [call("register", "Ran", 1)]);
    let ran = shown.chip(1, RAN);
    assert!(ran["look"] == "entered" && ran["busy"] == false, "{ran}");
}

#[gpui::test]
fn test_working_chip_shows_progress(cx: &mut TestAppContext) {
    let world = World::both();
    let go = world.hold();
    let mut shown = Shown::new(world, cx);
    shown.press("entry-1-1");
    shown.refresh_at_once();
    let ran = shown.chip(1, RAN);
    assert!(ran["busy"] == true && ran["text"] == "ran…", "{ran}");
    assert_eq!(shown.chip(1, ANA)["busy"], false, "only that player's");
    assert_eq!(shown.chip(2, RAN)["busy"], false, "only on that event");
    go.set();
    shown.settle();
}

/// The second click of a double click, or one on the row drawn a moment ago, must not send the entry twice.
#[gpui::test]
fn unit_a_second_click_while_tcg_plus_answers_sends_nothing(cx: &mut TestAppContext) {
    let world = World::both();
    let go = world.hold();
    let mut shown = Shown::new(world, cx);
    for chip in ["entry-1-1", "entry-1-1", "entry-1-2"] {
        shown.press(chip);
    }
    go.set();
    shown.settle();
    let mut calls = shown.world.calls();
    calls.sort();
    let expected = [call("register", "Ana", 1), call("register", "Ran", 1)];
    assert_eq!(calls, expected);
}

#[gpui::test]
fn test_a_request_runs_on_its_own_thread(cx: &mut TestAppContext) {
    let world = World::both();
    let asked_on = Arc::new(Mutex::new(BTreeSet::new()));
    let note = Arc::clone(&asked_on);
    let hook = move |_: &str| {
        let name = std::thread::current().name().map(str::to_owned);
        note.lock().expect("the note").insert(name);
    };
    *world.api.check_hook.lock().expect("the hook") = Some(Arc::new(hook));
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-1");
    let threads = asked_on.lock().expect("the note").clone();
    let expected = Some("bounty-board-entry".to_owned());
    assert_eq!(threads, BTreeSet::from([expected]));
    assert_eq!(shown.world.calls(), [call("register", "Ran", 1)]);
    assert_eq!(shown.look(1, RAN), "entered");
}

#[gpui::test]
fn test_an_answer_is_dropped_when_the_app_closed_meanwhile(cx: &mut TestAppContext) {
    let world = World::both();
    let go = world.hold();
    let log = Log::default();
    let _listening = log.listen();
    let mut shown = Shown::new(world, cx);
    shown.press("entry-1-1");
    let cx = shown.close();
    go.set();
    let dropped = "outcome of TCG+ request for player 1, event 1 not shown: its window is closed";
    log.wait_for(dropped, cx);
}

/// The event is gone from the list by the time TCG+ answers: the answer is told all the same.
#[gpui::test]
fn unit_an_answer_for_an_event_no_longer_listed_is_still_told(cx: &mut TestAppContext) {
    let world = World::both();
    let go = world.hold();
    let mut shown = Shown::new(world, cx);
    shown.press("entry-1-1");
    shown.world.change(|views| {
        views.remove(0);
    });
    shown.refresh_at_once();
    go.set();
    until(shown.cx, "the answer", |cx| !told(cx).is_empty());
    let message = shown.message();
    assert!(
        message.starts_with("ran is registered at Dragon Cards"),
        "{message}"
    );
}

// ------------------------------------------------------------------ the vault

/// The vault answers nothing but that it is locked, until it is told to work again.
fn lock_vault(world: &World) {
    world.vault.hook(Some(Arc::new(|_, _| {
        Some(Err(SecretVaultError("locked".to_owned())))
    })));
}

#[gpui::test]
fn test_store_cards_with_the_vault_locked_show_the_sign_in_button(cx: &mut TestAppContext) {
    let world = World::both();
    lock_vault(&world);
    let (mut shown, log) = logs_at(Level::ERROR, || Shown::new(world, cx));
    assert!(shown.chip_of(1, RAN).is_none() && shown.has("entry-1-register"));
    assert!(log.contains("TCG+ sessions unreadable"), "{log}");
}

/// Stores and Map only logged a locked vault, so the user was just told to sign in first.
#[gpui::test]
fn test_the_stores_tab_says_why_nobody_is_signed_in_when_the_vault_is_locked(
    cx: &mut TestAppContext,
) {
    const WHY: &str =
        "Windows Credential Manager couldn't be read or written. The details are in the log.";
    let world = World::both();
    lock_vault(&world);
    // who is signed in is kept once read, so the vault that locks again is another start of the app
    let again = World::both();
    lock_vault(&again);
    let locked = again.services.entries.signed_in_players();
    let locked = locked.expect("told apart from a bug");
    let ((), log) = logs_at(Level::WARN, || {
        let mut shown = Shown::new(world, cx);
        shown.refresh();
        assert_eq!(shown.message(), WHY);
        shown.world.vault.hook(None);
        shown.refresh();
        assert!(shown.chip_of(1, RAN).is_some(), "back with the vault");
        shown.tab.update(shown.cx, |tab, cx| {
            tab.entries
                .update(cx, |entries, cx| entries.apply(locked, cx));
        });
    });
    let told = log.matches(&format!("shown to user: {WHY}")).count();
    assert_eq!(told, 2, "once, and again after it worked: {log}");
}
