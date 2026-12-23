/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:17.128002
+ Revised: 	2026/12/23 15:00:22.514934
*/

//! Store events, their stores and history.

use super::{Scratch, committed, later, ok, statements, t0, t1};
use bounty_board_core::diff::Diff;
use bounty_board_core::events::FieldChange;
use bounty_board_core::money::Money;
use bounty_board_core::store::UnitOfWork;
use bounty_board_stores::changes::diff_store_events;
use bounty_board_stores::ports::StoreEvents;
use bounty_board_stores::store_events::{StoreEvent, StoredStoreEvent};
use bounty_board_stores::testing::{MADRID, store_event, utc};
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use std::collections::BTreeMap;

/// Stores a search that found `events`, those of `removed` among the stored ones being gone; returns the diff.
pub(crate) fn store_diff(
    scratch: &Scratch,
    events: &[StoreEvent],
    removed: &[i64],
    now: Timestamp,
) -> Diff<i64, StoreEvent> {
    committed(scratch, |work| {
        let stored = ok(work.store_events().stored());
        let diff = diff_store_events(&stored, events, |e| removed.contains(&e.id));
        ok(work.store_events().apply_diff(&diff, now));
        diff
    })
}

/// The stored event `id`.
pub(crate) fn stored_event(scratch: &Scratch, id: i64) -> StoreEvent {
    let stored = ok(scratch.work().store_events().stored());
    stored[&id].event.clone()
}

#[test]
fn test_store_events_round_trip_with_local_time() {
    let scratch = Scratch::new();
    let e = StoreEvent {
        registration_opens_at: Some(t0()),
        listed_at: Some(t0()),
        lottery: true,
        ..store_event(101)
    };
    store_diff(&scratch, std::slice::from_ref(&e), &[], t0());
    let mut work = scratch.work();
    let tracked = ok(work.store_events().tracked());
    let expected = BTreeMap::from([(
        e.id,
        StoredStoreEvent {
            event: e.clone(),
            removed: false,
        },
    )]);
    assert_eq!(ok(work.store_events().stored()), expected);
    assert_eq!(
        ok(work.store_events().store_names()),
        BTreeMap::from([(7, "Dragon Cards".to_owned())])
    );
    assert_eq!(ok(work.store_events().last_sync()), Some(t0()));
    assert_eq!(tracked.len(), 1);
    let tracked = &tracked[0];
    assert!(tracked.event == e && tracked.event.starts_at.time_zone().iana_name() == Some(MADRID));
    assert!(
        tracked.first_seen == t0()
            && tracked.removed_at.is_none()
            && tracked.last_changed_at.is_none()
    );
}

#[test]
fn test_store_events_without_fee_or_place_round_trip() {
    let scratch = Scratch::new();
    let e = StoreEvent {
        entry_fee: None,
        coordinates: None,
        capacity: None,
        ..store_event(101)
    };
    store_diff(&scratch, std::slice::from_ref(&e), &[], t0());
    assert_eq!(stored_event(&scratch, e.id), e);
}

#[test]
fn test_store_event_changes_removal_and_store_rename() {
    let scratch = Scratch::new();
    store_diff(&scratch, &[store_event(1), store_event(2)], &[], t0());
    let moved = StoreEvent {
        store_name: "Dragon Cards Vigo".to_owned(),
        entry_fee: Some(Money::new(700, "EUR")),
        ..store_event(1)
    };
    store_diff(&scratch, &[moved], &[2], t1());
    let mut work = scratch.work();
    let events = work.store_events();
    let tracked: BTreeMap<i64, _> = ok(events.tracked())
        .into_iter()
        .map(|t| (t.event.id, t))
        .collect();
    assert_eq!(
        ok(events.changes(1)),
        vec![(t1(), FieldChange::new("entry_fee", "€5", "€7"))]
    );
    assert!(
        ok(events.last_change(1, "entry_fee")) == Some(t1())
            && ok(events.last_change(1, "starts_at")).is_none()
    );
    assert!(ok(events.stored())[&2].removed && ok(events.last_sync()) == Some(t1()));
    assert!(
        tracked[&1].event.store_name == "Dragon Cards Vigo"
            && tracked[&1].last_changed_at == Some(t1())
    );
    assert!(
        tracked[&2].removed_at == Some(t1()) && tracked[&2].event.store_name == "Dragon Cards Vigo"
    ); // same store
}

#[test]
fn test_store_event_comes_back_after_removal() {
    let scratch = Scratch::new();
    store_diff(&scratch, &[store_event(1)], &[], t0());
    store_diff(&scratch, &[], &[1], t1());
    let diff = store_diff(
        &scratch,
        &[store_event(1)],
        &[],
        later(t1(), SignedDuration::from_hours(24)),
    );
    assert!(!diff.restored().is_empty());
    assert_eq!(
        ok(scratch.work().store_events().tracked())[0].removed_at,
        None
    );
}

#[test]
fn test_store_event_fee_must_have_both_parts() {
    let scratch = Scratch::new();
    store_diff(&scratch, &[store_event(101)], &[], t0());
    let refused = scratch
        .raw()
        .execute("UPDATE store_event SET fee_currency = NULL", [])
        .map_err(crate::errors::failed);
    super::assert_integrity(&refused.expect_err("the fee's two parts go together"));
}

#[test]
fn test_a_store_event_in_a_fixed_offset_is_stored_as_utc_and_comes_back_at_the_same_moment() {
    let scratch = Scratch::new();
    let e = StoreEvent {
        starts_at: utc(DateTime::constant(2026, 10, 10, 17, 0, 0, 0))
            .to_zoned_datetime(TimeZone::UTC),
        ..store_event(101)
    };
    store_diff(&scratch, std::slice::from_ref(&e), &[], t0());
    assert_eq!(stored_event(&scratch, e.id).starts_at, e.starts_at);
    let stored: String = scratch
        .raw()
        .query_row("SELECT starts_at FROM store_event", [], |row| row.get(0))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(stored, "2026-10-10 17:00:00.000000");
}

/// Whether a lower-cased statement reads the `store` table alone, however it is laid out and whatever follows the
/// table's name.
fn reads_the_store_table(sql: &str) -> bool {
    let words: Vec<&str> = sql.split_whitespace().collect();
    words.first() == Some(&"select")
        && words.windows(2).any(|pair| pair == ["from", "store"])
        && !sql.contains("store_event")
}

#[test]
fn unit_a_read_of_one_store_counts_as_a_read_of_the_store_table() {
    for read in [
        "select id, name from store",
        "select name from store where id = ?1",
        "select store.name\nfrom store\nwhere store.id = ?",
    ] {
        assert!(reads_the_store_table(read), "{read}");
    }
    for other in [
        "select id from store_event where id = ?1",
        "select e.id from store_event e join store on store.id = e.store_id",
        "insert into store (id, name) values (?1, ?2)",
    ] {
        assert!(!reads_the_store_table(other), "{other}");
    }
}

#[test]
fn test_a_store_with_many_events_is_written_once_per_sync() {
    let scratch = Scratch::new();
    let events: Vec<StoreEvent> = (1..9).map(store_event).collect(); // all at store 7
    let mut work = scratch.work();
    let sent = statements(&mut work, |work| {
        let stored = ok(work.store_events().stored());
        let diff = diff_store_events(&stored, &events, |_| false);
        ok(work.store_events().apply_diff(&diff, t0()));
    });
    ok(work.commit());
    let store_writes = sent
        .iter()
        .filter(|s| s.starts_with("insert into store ") || s.starts_with("update store "))
        .count();
    let store_reads = sent.iter().filter(|s| reads_the_store_table(s)).count();
    assert!(store_writes == 1 && store_reads <= 1, "{sent:#?}");
    let mut work = scratch.work();
    assert_eq!(
        ok(work.store_events().store_names()),
        BTreeMap::from([(7, "Dragon Cards".to_owned())])
    );
    assert_eq!(ok(work.store_events().stored()).len(), 8);
}

#[test]
fn unit_a_store_event_gone_meanwhile_is_missing() {
    let scratch = Scratch::new();
    let matched = bounty_board_core::diff::Match {
        key: 404,
        value: store_event(404),
        changes: vec![],
        restored: false,
    };
    for diff in [
        Diff {
            matched: vec![matched],
            ..Diff::default()
        },
        Diff {
            removed: vec![404],
            ..Diff::default()
        },
    ] {
        let error = super::failing(&scratch, |work| work.store_events().apply_diff(&diff, t0()));
        assert_eq!(
            error,
            bounty_board_core::store::StoreError::Missing("store event 404".to_owned())
        );
    }
}

#[test]
fn unit_a_store_keeps_its_newest_name_and_is_not_rewritten_when_it_has_not_changed() {
    let scratch = Scratch::new();
    let raw = scratch.raw();
    let watch = "CREATE TABLE store_writes (id INTEGER); \
         CREATE TRIGGER store_written AFTER UPDATE ON store BEGIN INSERT INTO store_writes VALUES (old.id); END";
    raw.execute_batch(watch)
        .unwrap_or_else(|error| panic!("{error}"));
    let renamed = StoreEvent {
        store_name: "Dragon Cards Vigo".to_owned(),
        ..store_event(2)
    };
    store_diff(&scratch, &[store_event(1), renamed.clone()], &[], t0());
    let names = ok(scratch.work().store_events().store_names());
    assert_eq!(names, BTreeMap::from([(7, "Dragon Cards Vigo".to_owned())]));
    store_diff(&scratch, std::slice::from_ref(&renamed), &[], t1());
    assert_eq!(scratch.count("SELECT count(*) FROM store_writes"), 0);
    store_diff(&scratch, &[store_event(1)], &[], t1());
    assert_eq!(scratch.count("SELECT count(*) FROM store_writes"), 1);
}

/// Rows last seen while the PC's clock was ahead made every newly listed event look older than the last search.
#[test]
fn regression_a_search_after_the_clock_was_put_back_is_the_last_one() {
    let scratch = Scratch::new();
    store_diff(&scratch, &[store_event(1), store_event(2)], &[], t1());
    store_diff(&scratch, &[store_event(2)], &[], t0());
    assert_eq!(ok(scratch.work().store_events().last_sync()), Some(t0()));
}
