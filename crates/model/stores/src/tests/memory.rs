/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.662930
+ Revised: 	2026/12/15 15:07:05.662930
*/

//! The in-memory store events and venues (`testing::memory`) keep what the SQLite repositories keep, so the use
//! cases above can be tested on them.

use crate::changes::diff_store_events;
use crate::ports::{StoreEventStore, VenueCache};
use crate::store_events::StoreEvent;
use crate::testing::memory::{MemoryStoreEvents, MemoryVenues};
use crate::testing::{in_madrid, store_event};
use bounty_board_core::diff::{Diff, Match};
use bounty_board_core::events::FieldChange;
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_core::store::StoreError;
use bounty_board_core::testing::start;
use jiff::civil::DateTime;
use jiff::{SignedDuration, Timestamp};

fn later(hours: i64) -> Timestamp {
    start()
        .checked_add(SignedDuration::from_hours(hours))
        .expect("a later moment")
}

/// Two events listed at `start()` (event 2 starts first), then event 1 read again cancelled under its store's new
/// name an hour later, which leaves event 2 removed.
fn listed_then_changed() -> Result<(MemoryStoreEvents, StoreEvent), StoreError> {
    let mut store = MemoryStoreEvents::default();
    let early = StoreEvent {
        starts_at: in_madrid(DateTime::constant(2026, 10, 9, 10, 0, 0, 0)),
        ..store_event(2)
    };
    let first = diff_store_events(&store.stored()?, &[store_event(1), early.clone()], |_| true);
    store.apply_diff(&first, start())?;
    assert_eq!(store.last_sync()?, Some(start()));
    let renamed = StoreEvent {
        store_name: "Dragon Cards II".to_owned(),
        cancelled: true,
        ..store_event(1)
    };
    let second = diff_store_events(&store.stored()?, &[renamed], |_| true);
    assert_eq!(second.removed, [2]);
    store.apply_diff(&second, later(1))?;
    Ok((store, early))
}

#[test]
fn unit_a_diff_is_stored_with_its_stores_and_removals() -> Result<(), StoreError> {
    let (mut store, early) = listed_then_changed()?;
    let stored = store.stored()?;
    assert!(stored[&2].removed && !stored[&1].removed);
    assert_eq!(
        stored[&2].event.store_name, "Dragon Cards II",
        "a store's newest name"
    );
    assert_eq!(store.store_names()?[&7], "Dragon Cards II");
    let back = diff_store_events(&store.stored()?, &[early], |_| true);
    store.apply_diff(&back, later(2))?;
    assert!(
        !store.stored()?[&2].removed,
        "found again: no longer removed"
    );
    assert_eq!(store.last_sync()?, Some(later(2)));
    Ok(())
}

#[test]
fn unit_a_diff_is_stored_with_its_history() -> Result<(), StoreError> {
    let (mut store, _) = listed_then_changed()?;
    let tracked = store.tracked()?;
    let ids: Vec<i64> = tracked.iter().map(|t| t.event.id).collect();
    assert_eq!(ids, [2, 1], "by start");
    assert_eq!(tracked[0].removed_at, Some(later(1)));
    assert_eq!(tracked[1].last_changed_at, Some(later(1)));
    assert_eq!(tracked[1].first_seen, start());
    assert_eq!(store.last_change(1, "cancelled")?, Some(later(1)));
    assert_eq!(store.last_change(1, "address")?, None);
    let cancelled = FieldChange::new("cancelled", "no", "yes");
    assert_eq!(store.changes(1)?, [(later(1), cancelled)]);
    Ok(())
}

#[test]
fn unit_changes_come_newest_first_then_latest_recorded_first() -> Result<(), StoreError> {
    let mut store = MemoryStoreEvents::default();
    store.apply_diff(
        &Diff {
            added: vec![store_event(1)],
            ..Diff::default()
        },
        start(),
    )?;
    let changed = |changes: Vec<FieldChange>| Diff {
        matched: vec![Match {
            key: 1,
            value: store_event(1),
            changes,
            restored: false,
        }],
        ..Diff::default()
    };
    store.apply_diff(
        &changed(vec![FieldChange::new("address", "a", "b")]),
        start(),
    )?;
    store.apply_diff(
        &changed(vec![FieldChange::new("series", "c", "d")]),
        start(),
    )?;
    store.apply_diff(
        &changed(vec![FieldChange::new("capacity", "1", "2")]),
        later(1),
    )?;
    let fields: Vec<String> = store
        .changes(1)?
        .into_iter()
        .map(|(_, c)| c.field)
        .collect();
    assert_eq!(fields, ["capacity", "series", "address"]);
    Ok(())
}

#[test]
fn unit_changing_an_event_never_stored_is_an_error() {
    let mut store = MemoryStoreEvents::default();
    let gone = Diff::<i64, StoreEvent> {
        removed: vec![9],
        ..Diff::default()
    };
    assert_eq!(
        store.apply_diff(&gone, start()),
        Err(StoreError::Missing("store event 9".to_owned()))
    );
    let matched = Diff {
        matched: vec![Match {
            key: 9,
            value: store_event(9),
            changes: Vec::new(),
            restored: false,
        }],
        ..Diff::default()
    };
    assert!(store.apply_diff(&matched, start()).is_err());
    assert_eq!(store.last_sync(), Ok(None));
}

#[test]
fn unit_the_venue_cache_keeps_hits_misses_and_countries() -> Result<(), StoreError> {
    let mut venues = MemoryVenues::default();
    let elx = Place {
        coordinates: Coordinates::new(38.26, -0.7),
        country: "ES".to_owned(),
    };
    venues.put("Elx", Some(&elx), start())?;
    venues.put("Nowhere", None, start())?;
    assert_eq!(venues.known()?["Elx"], Some(elx.coordinates));
    assert_eq!(venues.known()?["Nowhere"], None);
    assert_eq!(venues.countries()?["Nowhere"].as_deref(), Some(""));
    assert_eq!(venues.lookups["Elx"].looked_up_at, start());
    Ok(())
}
