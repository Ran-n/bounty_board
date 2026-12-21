/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:27.435903
+ Revised: 	2026/12/20 15:29:27.435903
*/

//! What each answer of TCG+ to an entry is told as.

use super::{
    arming::opening,
    made_up::{ANA, RAN, World},
    shown::Shown,
};
use crate::messages::Kind;
use bounty_board_core::{failures::SourceError, log_capture::logs_at, store::StoreError};
use bounty_board_entries::{EntryOutcome, EntryResult};
use gpui::TestAppContext;
use std::collections::BTreeSet;
use tracing::Level;

/// What a click on ran's chip is told as when TCG+ answers `answer`.
fn answered(answer: &EntryResult, cx: &mut TestAppContext) -> (Kind, String) {
    let world = World::both();
    world.api.with(|state| state.answer = answer.clone());
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-1");
    let told = shown.told().pop().expect("a message");
    shown.close();
    told
}

#[gpui::test]
fn test_each_answer_is_reported(cx: &mut TestAppContext) {
    use EntryOutcome::{NotEntered, Refused, TimeClash, Waitlisted};
    for (outcome, detail, expected) in [
        (Waitlisted, "", "ran is on the waiting list"),
        (Refused, "penalty user", "TCG+ refused ran: penalty user"),
        (
            TimeClash,
            "",
            "ran is already entered in another event starting within 2 hours",
        ),
        (NotEntered, "", "TCG+ has no entry of ran's at Dragon Cards"),
    ] {
        let answer = EntryResult::with_detail(outcome, detail);
        let (_, text) = answered(&answer, cx);
        assert!(text.contains(expected), "{outcome}: {text}");
    }
}

#[gpui::test]
fn test_no_entry_to_cancel_is_news_and_a_clash_a_problem(cx: &mut TestAppContext) {
    let nothing = EntryResult::new(EntryOutcome::NotEntered);
    assert_eq!(answered(&nothing, cx).0, Kind::Done);
    let clash = EntryResult::with_detail(EntryOutcome::TimeClash, "Hobby Port");
    assert_eq!(answered(&clash, cx).0, Kind::Failure);
}

/// Hobby Port's event starts an hour and a half after Dragon Cards'.
#[gpui::test]
fn test_a_clash_the_app_places_names_the_other_entry(cx: &mut TestAppContext) {
    let world = World::both();
    world.api.with(|state| {
        let entered = ("bnid-1".to_owned(), BTreeSet::from([2]));
        state.entries.extend([entered]);
        state.answer = EntryResult::new(EntryOutcome::TimeClash);
    });
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-1");
    let message = shown.message();
    let expected = "ran is already entered at Hobby Port, Sat 10 Oct · 18:30, which starts within 2 hours of Dragon Cards";
    assert!(message.starts_with(expected), "{message}");
    assert_eq!(shown.look(1, RAN), "enter");
}

#[gpui::test]
fn test_tcg_plus_down_is_shown(cx: &mut TestAppContext) {
    let world = World::both();
    let offline = SourceError::Unreachable("offline".to_owned());
    world.api.with(|state| state.down = Some(offline));
    let mut shown = Shown::new(world, cx);
    let ((), log) = logs_at(Level::WARN, || shown.click("entry-1-1"));
    assert_eq!(
        shown.message(),
        "Couldn't reach TCG+. Check the internet connection and try again in a while."
    );
    assert_eq!(shown.chip(1, RAN)["busy"], false, "usable again");
    assert!(
        log.contains("WARN") && log.contains("TCG+ request for player 1, event 1 failed"),
        "{log}"
    );
    assert!(
        !log.contains("ERROR"),
        "a foreseen failure is no bug: {log}"
    );
}

#[gpui::test]
fn test_an_expired_session_drops_that_players_chip(cx: &mut TestAppContext) {
    let world = World::both();
    world.api.with(|state| state.valid.remove("token-1"));
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-1");
    let message = shown.message();
    assert!(message.contains("TCG+ signed ran out"), "{message}");
    assert!(shown.chip_of(1, RAN).is_none() && shown.chip_of(1, ANA).is_some());
}

#[gpui::test]
fn test_a_bug_while_asking_tcg_plus_frees_the_chip(cx: &mut TestAppContext) {
    let world = World::both();
    world.break_down();
    let mut shown = Shown::new(world, cx);
    let ((), log) = logs_at(Level::ERROR, || shown.click("entry-1-1"));
    assert_eq!(
        shown.message(),
        "Something went wrong inside the app. The details are in the log."
    );
    assert!(
        log.contains("TCG+ request for player") && log.contains("division by zero"),
        "{log}"
    );
    assert_eq!(shown.chip(1, RAN)["busy"], false);
}

/// An error nobody foresaw is a bug: in the log in full, as an error, like a panic.
#[gpui::test]
fn unit_an_error_that_is_a_bug_is_logged_as_one(cx: &mut TestAppContext) {
    let mut shown = Shown::new(opening(), cx);
    let full = StoreError::Failed("disk full".to_owned());
    shown.world.uow.fail_with(Some(full));
    let ((), log) = logs_at(Level::WARN, || shown.click("entry-1-1"));
    assert!(
        log.contains("ERROR") && log.contains("arming player 1, TCG+ event 1 failed"),
        "{log}"
    );
    assert!(log.contains("disk full"), "{log}");
    let message = shown.message();
    assert!(!message.contains("disk full"), "{message}");
    assert_eq!(shown.look(1, RAN), "arm");
}
