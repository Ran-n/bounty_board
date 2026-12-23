/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:04.576037
+ Revised: 	2026/12/15 16:23:37.291900
*/

//! Change detection between the store events stored and those TCG+ lists now: identity is the TCG+ ID, and a
//! change is a tracked field whose stored form ([`crate::fields`]) differs.

use crate::fields::stored_fields_in;
use crate::store_events::{StoreEvent, StoredStoreEvent};
use bounty_board_core::diff::{Diff, Match};
use bounty_board_core::events::FieldChange;
use jiff::tz::TimeZone;
use std::collections::{BTreeMap, HashSet};

/// The tracked fields whose stored form differs between `old` and `new`, in [`STORE_EVENT_FIELDS`]' order.
pub fn store_event_changes(old: &StoreEvent, new: &StoreEvent) -> Vec<FieldChange> {
    store_event_changes_in(old, new, &TimeZone::system())
}

/// [`store_event_changes`] with the registration opening on `local`'s clock.
pub fn store_event_changes_in(
    old: &StoreEvent,
    new: &StoreEvent,
    local: &TimeZone,
) -> Vec<FieldChange> {
    stored_fields_in(old, local)
        .into_iter()
        .zip(stored_fields_in(new, local))
        .filter(|((_, was), (_, now))| was != now)
        .map(|((name, was), (_, now))| FieldChange::new(name, was, now))
        .collect()
}

/// Compares by TCG+ ID.
///
/// Only stored events for which `expected` holds can be reported removed: an event that has started, or now lies
/// outside the searched area, is missing from the list for that reason alone.
///
/// Removed events are listed by ascending ID. Python listed them in the order of its stored dict, the row order of
/// an unordered `SELECT` on `store_event` joined to `store`; run on SQLite with events of several stores inserted
/// out of order (2026-12-15) it came back by ascending event ID, though no query promised it. Here it is promised.
pub fn diff_store_events(
    stored: &BTreeMap<i64, StoredStoreEvent>,
    fetched: &[StoreEvent],
    expected: impl Fn(&StoreEvent) -> bool,
) -> Diff<i64, StoreEvent> {
    let mut result = Diff::default();
    let mut seen = HashSet::new();
    for event in fetched {
        seen.insert(event.id);
        match stored.get(&event.id) {
            None => result.added.push(event.clone()),
            Some(old) => result.matched.push(Match {
                key: event.id,
                value: event.clone(),
                changes: store_event_changes(&old.event, event),
                restored: old.removed,
            }),
        }
    }
    result.removed = stored
        .iter()
        .filter(|(id, old)| !seen.contains(id) && !old.removed && expected(&old.event))
        .map(|(id, _)| *id)
        .collect();
    result
}
