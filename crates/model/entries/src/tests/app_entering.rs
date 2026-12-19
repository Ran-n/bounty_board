/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.807318
+ Revised: 	2026/12/16 03:56:13.148758
*/

//! Entering a player in a store event with their own account, the questionnaire's answers with it.

use super::app_questions::asking;
use super::world::{Wired, ana_account, call, ran_account};
use crate::{EntryConditions, EntryError, EntryOutcome, EntryResult, Questionnaire};
use bounty_board_core::failures::SourceError;
use jiff::{SignedDuration, ToSpan};
use std::collections::{BTreeMap, BTreeSet};

fn entries_of(account: &str, events: &[i64]) -> BTreeMap<String, BTreeSet<i64>> {
    BTreeMap::from([(account.to_owned(), events.iter().copied().collect())])
}

#[test]
fn test_register_enters_that_player_with_their_own_account() {
    let w = Wired::new();
    w.keep(w.ran, "token-1", &ran_account());
    w.keep(w.ana, "token-2", &ana_account());
    assert_eq!(
        w.entries.register(w.ana, 5, &[]).unwrap(),
        EntryResult::new(EntryOutcome::Registered)
    );
    assert_eq!(w.calls(), [call("register", "Ana", 5)]);
    assert_eq!(w.entries.entered(w.ana, 5), Some(true));
    assert_ne!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_the_waiting_list_counts_as_entered() {
    let w = Wired::signed_in();
    w.api
        .with(|s| s.answer = EntryResult::new(EntryOutcome::Waitlisted));
    assert_eq!(
        w.entries.register(w.ran, 5, &[]).unwrap().outcome,
        EntryOutcome::Waitlisted
    );
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_a_refusal_leaves_the_event_not_entered() {
    for answer in [
        EntryResult::with_detail(EntryOutcome::Refused, "penalty user"),
        EntryResult::new(EntryOutcome::NeedsAddress),
    ] {
        let w = Wired::signed_in();
        w.api.with(|s| s.answer = answer.clone());
        assert_eq!(w.entries.register(w.ran, 5, &[]).unwrap(), answer);
        assert_ne!(w.entries.entered(w.ran, 5), Some(true));
    }
}

#[test]
fn test_a_blocked_event_is_never_sent() {
    let w = Wired::signed_in();
    let in_an_hour = w
        .clock_now()
        .checked_add(SignedDuration::from_hours(1))
        .unwrap();
    w.api.with(|s| {
        s.conditions_for = BTreeMap::from([
            (5, asking(Questionnaire::unsupported(Vec::new()))),
            (6, EntryConditions::opening(in_an_hour)),
        ]);
    });
    assert_eq!(
        w.entries.register(w.ran, 5, &[]).unwrap().outcome,
        EntryOutcome::NeedsSite
    );
    assert_eq!(
        w.entries.register(w.ran, 6, &[]).unwrap().outcome,
        EntryOutcome::NotOpen
    );
    assert!(w.calls().is_empty());
}

#[test]
fn test_registration_opens_on_the_clock() {
    let w = Wired::signed_in();
    let in_an_hour = w
        .clock_now()
        .checked_add(SignedDuration::from_hours(1))
        .unwrap();
    w.api
        .with(|s| s.conditions_for = BTreeMap::from([(6, EntryConditions::opening(in_an_hour))]));
    w.clock.advance(1.hour());
    assert_eq!(
        w.entries.register(w.ran, 6, &[]).unwrap().outcome,
        EntryOutcome::Registered
    );
}

#[test]
fn test_an_entry_made_before_the_app_knew_is_not_entered_again() {
    let w = Wired::signed_in();
    // entered on the site; the app hasn't read the entries yet
    w.api.with(|s| s.entries = entries_of("bnid-1", &[5]));
    assert_eq!(w.entries.entered(w.ran, 5), None);
    assert_eq!(
        w.entries.register(w.ran, 5, &[]).unwrap().outcome,
        EntryOutcome::AlreadyEntered
    );
    assert!(w.calls().is_empty());
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_unknown_entries_are_read_once_before_registering() {
    let w = Wired::signed_in();
    w.api.with(|s| s.entries = entries_of("bnid-1", &[6]));
    assert_eq!(
        w.entries.register(w.ran, 5, &[]).unwrap().outcome,
        EntryOutcome::Registered
    );
    assert_eq!(w.entries.entered(w.ran, 6), Some(true));
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_reading_unknown_entries_failing_is_raised_without_registering() {
    let w = Wired::signed_in();
    w.api
        .with(|s| s.down = Some(SourceError::Unreachable("offline".to_owned())));
    let found = w.entries.register(w.ran, 5, &[]);
    assert!(
        matches!(&found, Err(EntryError::Source(e)) if e.to_string() == "offline"),
        "{found:?}"
    );
    assert!(w.calls().is_empty());
    assert_eq!(w.entries.entered(w.ran, 5), None);
}

#[test]
fn test_tcg_plus_down_is_raised_to_the_caller() {
    let w = Wired::signed_in();
    w.api
        .with(|s| s.down = Some(SourceError::Unreachable("offline".to_owned())));
    let found = w.entries.register(w.ran, 5, &[]);
    assert!(
        matches!(&found, Err(EntryError::Source(e)) if e.to_string() == "offline"),
        "{found:?}"
    );
}

#[test]
fn test_fire_sends_the_entry_and_reads_nothing_first() {
    let w = Wired::signed_in();
    w.api.with(|s| s.reads.clear());
    assert_eq!(
        w.entries.fire(w.ran, 5).unwrap(),
        EntryResult::new(EntryOutcome::Registered)
    );
    assert_eq!(w.calls(), [call("register", "Ran", 5)]);
    assert!(w.api.with(|s| s.reads.is_empty()));
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_fire_for_an_entry_already_known_sends_nothing() {
    let w = Wired::signed_in();
    w.api.with(|s| s.entries = entries_of("bnid-1", &[5]));
    w.entries.refresh(None);
    assert_eq!(
        w.entries.fire(w.ran, 5).unwrap(),
        EntryResult::new(EntryOutcome::AlreadyEntered)
    );
    assert!(w.calls().is_empty());
}
