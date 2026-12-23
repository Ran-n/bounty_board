/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.332639
+ Revised: 	2026/12/16 04:46:16.332639
*/

//! The automatic entry rule tables: rules round-trip with their days and types, the store scope's check, cascades
//! from players, stores and events, hand-disarm skips.

use super::auto_entries::t0;
use super::players::named;
use super::store_events::store_diff;
use super::{Scratch, assert_integrity, committed, failing, ok};
use bounty_board_core::store::StoreError;
use bounty_board_entries::auto_entry_rules::{AutoEntryRule, RuleScope};
use bounty_board_entries::ports::EntryRules;
use bounty_board_players::ports::Players;
use bounty_board_stores::store_events::StoreEvent;
use bounty_board_stores::testing::store_event;
use std::collections::BTreeSet;

/// Store event 5 at store 7, and the player Alba; returns her ID.
fn seeded(scratch: &Scratch) -> i64 {
    let event = StoreEvent {
        store_id: 7,
        ..store_event(5)
    };
    store_diff(scratch, &[event], &[], t0());
    committed(scratch, |work| {
        ok(work.players().save(&named("Alba")))
            .id
            .unwrap_or_default()
    })
}

fn kinds(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn rule(player_id: i64, scope: RuleScope, store_id: Option<i64>) -> AutoEntryRule {
    AutoEntryRule {
        scope,
        store_id,
        ..AutoEntryRule::new(player_id)
    }
}

#[test]
fn test_a_rule_round_trips_with_its_days_and_types() {
    let scratch = Scratch::new();
    let alba = seeded(&scratch);
    let habit = AutoEntryRule {
        weekdays: BTreeSet::from([0, 4]),
        kinds: kinds(&["Store Tournament"]),
        ..rule(alba, RuleScope::Store, Some(7))
    };
    let saved = committed(&scratch, |work| {
        let saved = ok(work.auto_entry_rules().save(&habit));
        let radius = AutoEntryRule {
            position: 1,
            ..rule(alba, RuleScope::Radius, None)
        };
        ok(work.auto_entry_rules().save(&radius));
        saved
    });
    let all = ok(scratch.work().auto_entry_rules().all());
    let [first, second] = &all[..] else {
        panic!("two rules: {all:?}")
    };
    assert!(saved.id.is_some());
    assert_eq!(
        *first,
        AutoEntryRule {
            id: saved.id,
            ..habit
        }
    );
    assert!(
        second.scope == RuleScope::Radius
            && second.kinds.is_empty()
            && second.weekdays == (0..7).collect()
    );
}

#[test]
fn test_saving_again_replaces_the_days_and_types() {
    let scratch = Scratch::new();
    let alba = seeded(&scratch);
    let first = AutoEntryRule {
        kinds: kinds(&["Pre-release", "Other"]),
        ..AutoEntryRule::new(alba)
    };
    let saved = committed(&scratch, |work| ok(work.auto_entry_rules().save(&first)));
    committed(&scratch, |work| {
        let again = AutoEntryRule {
            weekdays: BTreeSet::from([6]),
            kinds: kinds(&["Other"]),
            id: saved.id,
            ..AutoEntryRule::new(alba)
        };
        ok(work.auto_entry_rules().save(&again));
    });
    let all = ok(scratch.work().auto_entry_rules().all());
    let [stored] = &all[..] else {
        panic!("one rule: {all:?}")
    };
    assert!(stored.weekdays == BTreeSet::from([6]) && stored.kinds == kinds(&["Other"]));
}

#[test]
fn test_saving_a_deleted_rule_says_so() {
    let scratch = Scratch::new();
    let alba = seeded(&scratch);
    let gone = AutoEntryRule {
        id: Some(404),
        ..AutoEntryRule::new(alba)
    };
    let error = failing(&scratch, |work| work.auto_entry_rules().save(&gone));
    assert_eq!(
        error,
        StoreError::Missing("no automatic entry rule 404".to_owned())
    );
}

#[test]
fn test_the_store_scope_needs_a_store_and_only_it_has_one() {
    let scratch = Scratch::new();
    let alba = seeded(&scratch);
    let no_store = rule(alba, RuleScope::Store, None);
    assert_integrity(&failing(&scratch, |work| {
        work.auto_entry_rules().save(&no_store)
    }));
    let favourites_at_a_store = rule(alba, RuleScope::Favourites, Some(7));
    assert_integrity(&failing(&scratch, |work| {
        work.auto_entry_rules().save(&favourites_at_a_store)
    }));
}

#[test]
fn test_deleting_a_rule_takes_its_days_and_types() {
    let scratch = Scratch::new();
    let alba = seeded(&scratch);
    let with_kind = AutoEntryRule {
        kinds: kinds(&["Other"]),
        ..AutoEntryRule::new(alba)
    };
    let saved = committed(&scratch, |work| {
        ok(work.auto_entry_rules().save(&with_kind))
    });
    committed(&scratch, |work| {
        ok(work.auto_entry_rules().delete(saved.id.unwrap_or_default()))
    });
    assert_eq!(scratch.count("SELECT COUNT(*) FROM auto_entry_rule_day"), 0);
    assert_eq!(
        scratch.count("SELECT COUNT(*) FROM auto_entry_rule_kind"),
        0
    );
}

#[test]
fn test_deleting_the_player_or_the_store_deletes_their_rules() {
    let scratch = Scratch::new();
    let alba = seeded(&scratch);
    let bo = committed(&scratch, |work| {
        ok(work
            .auto_entry_rules()
            .save(&rule(alba, RuleScope::Store, Some(7))));
        let bo = ok(work.players().save(&named("Bo"))).id.unwrap_or_default();
        ok(work.auto_entry_rules().save(&AutoEntryRule::new(bo)));
        bo
    });
    scratch
        .raw()
        .execute("DELETE FROM store WHERE id = 7", [])
        .unwrap_or_else(|error| panic!("{error}"));
    committed(&scratch, |work| {
        let owners: Vec<i64> = ok(work.auto_entry_rules().all())
            .iter()
            .map(|r| r.player_id)
            .collect();
        assert_eq!(owners, vec![bo]);
        ok(work.players().delete(bo));
    });
    assert_eq!(ok(scratch.work().auto_entry_rules().all()), vec![]);
}

#[test]
fn test_skips_are_kept_once_and_go_with_the_player_or_the_event() {
    let scratch = Scratch::new();
    let alba = seeded(&scratch);
    committed(&scratch, |work| {
        ok(work.auto_entry_rules().skip(alba, 5));
        ok(work.auto_entry_rules().skip(alba, 5));
    });
    assert_eq!(
        ok(scratch.work().auto_entry_rules().skipped()),
        BTreeSet::from([(alba, 5)])
    );
    scratch
        .raw()
        .execute("DELETE FROM store_event WHERE id = 5", [])
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        ok(scratch.work().auto_entry_rules().skipped()),
        BTreeSet::new()
    );
}

#[test]
fn unit_a_stored_scope_this_app_does_not_know_is_an_error() {
    let scratch = Scratch::new();
    let alba = seeded(&scratch);
    let raw = scratch.raw();
    raw.execute_batch("PRAGMA ignore_check_constraints = ON")
        .unwrap_or_else(|error| panic!("{error}"));
    raw.execute(
        "INSERT INTO auto_entry_rule (player_id, scope, store_id, position) VALUES (?1, 'moon', NULL, 0)",
        [alba],
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let error = failing(&scratch, |work| work.auto_entry_rules().all());
    assert_eq!(
        error,
        StoreError::Failed("'moon' is not a valid RuleScope".to_owned())
    );
}
