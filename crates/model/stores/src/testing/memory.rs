/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.161484
+ Revised: 	2026/12/15 15:07:05.161484
*/

//! The store events and the geocoding cache in memory, keeping what the SQLite repositories keep (stores with
//! their newest name and link, the change history, the removal and last-seen times), for the use cases' tests.

use crate::ports::{StoreEventStore, VenueCache};
use crate::store_events::{StoreEvent, StoredStoreEvent, TrackedStoreEvent};
use bounty_board_core::diff::Diff;
use bounty_board_core::events::FieldChange;
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_core::store::StoreError;
use jiff::Timestamp;
use std::collections::BTreeMap;

/// One stored event: the event as last read (its store's name and link are the store's), and its times.
#[derive(Debug, Clone)]
struct Row {
    event: StoreEvent,
    first_seen: Timestamp,
    last_seen: Timestamp,
    removed_at: Option<Timestamp>,
}

/// One recorded change.
#[derive(Debug, Clone)]
struct ChangeRow {
    event_id: i64,
    change: FieldChange,
    detected_at: Timestamp,
}

/// The store events, their stores and their changes.
#[derive(Debug, Clone, Default)]
pub struct MemoryStoreEvents {
    rows: BTreeMap<i64, Row>,
    /// Store ID → (name, link), each the newest seen.
    stores: BTreeMap<i64, (String, String)>,
    changes: Vec<ChangeRow>,
}

impl MemoryStoreEvents {
    /// `event` with its store's newest name and link.
    fn as_stored(&self, row: &Row) -> StoreEvent {
        let mut event = row.event.clone();
        if let Some((name, link)) = self.stores.get(&event.store_id) {
            event.store_name.clone_from(name);
            event.store_link.clone_from(link);
        }
        event
    }

    fn row(&mut self, event_id: i64) -> Result<&mut Row, StoreError> {
        self.rows
            .get_mut(&event_id)
            .ok_or_else(|| StoreError::Missing(format!("store event {event_id}")))
    }

    fn changes_of(&self, event_id: i64) -> impl Iterator<Item = &ChangeRow> {
        self.changes
            .iter()
            .filter(move |row| row.event_id == event_id)
    }
}

impl StoreEventStore for MemoryStoreEvents {
    fn stored(&mut self) -> Result<BTreeMap<i64, StoredStoreEvent>, StoreError> {
        Ok(self
            .rows
            .iter()
            .map(|(id, row)| {
                let stored = StoredStoreEvent {
                    event: self.as_stored(row),
                    removed: row.removed_at.is_some(),
                };
                (*id, stored)
            })
            .collect())
    }

    fn apply_diff(
        &mut self,
        diff: &Diff<i64, StoreEvent>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let listed = diff
            .added
            .iter()
            .chain(diff.matched.iter().map(|m| &m.value));
        for event in listed {
            let store = (event.store_name.clone(), event.store_link.clone());
            self.stores.insert(event.store_id, store);
        }
        for event in &diff.added {
            let row = Row {
                event: event.clone(),
                first_seen: now,
                last_seen: now,
                removed_at: None,
            };
            self.rows.insert(event.id, row);
        }
        for found in &diff.matched {
            let row = self.row(found.key)?;
            row.event = found.value.clone();
            (row.last_seen, row.removed_at) = (now, None);
            self.changes
                .extend(found.changes.iter().map(|change| ChangeRow {
                    event_id: found.key,
                    change: change.clone(),
                    detected_at: now,
                }));
        }
        for event_id in &diff.removed {
            self.row(*event_id)?.removed_at = Some(now);
        }
        Ok(())
    }

    fn tracked(&mut self) -> Result<Vec<TrackedStoreEvent>, StoreError> {
        let mut tracked: Vec<TrackedStoreEvent> = self
            .rows
            .values()
            .map(|row| TrackedStoreEvent {
                event: self.as_stored(row),
                first_seen: row.first_seen,
                removed_at: row.removed_at,
                last_changed_at: self.changes_of(row.event.id).map(|c| c.detected_at).max(),
            })
            .collect();
        tracked.sort_by_key(|t| (t.event.starts_at.timestamp(), t.event.id));
        Ok(tracked)
    }

    fn last_sync(&mut self) -> Result<Option<Timestamp>, StoreError> {
        Ok(self.rows.values().map(|row| row.last_seen).max())
    }

    fn last_change(&mut self, event_id: i64, field: &str) -> Result<Option<Timestamp>, StoreError> {
        Ok(self
            .changes_of(event_id)
            .filter(|row| row.change.field == field)
            .map(|row| row.detected_at)
            .max())
    }

    fn changes(&mut self, event_id: i64) -> Result<Vec<(Timestamp, FieldChange)>, StoreError> {
        let mut rows: Vec<(usize, &ChangeRow)> = self
            .changes
            .iter()
            .enumerate()
            .filter(|(_, row)| row.event_id == event_id)
            .collect();
        rows.sort_by_key(|(order, row)| std::cmp::Reverse((row.detected_at, *order)));
        Ok(rows
            .into_iter()
            .map(|(_, row)| (row.detected_at, row.change.clone()))
            .collect())
    }

    fn store_names(&mut self) -> Result<BTreeMap<i64, String>, StoreError> {
        Ok(self
            .stores
            .iter()
            .map(|(id, (name, _))| (*id, name.clone()))
            .collect())
    }
}

/// What one lookup found, as the cache keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Lookup {
    pub coordinates: Option<Coordinates>,
    /// Empty when the lookup gave none; `None` for a lookup stored before countries were asked for.
    pub country: Option<String>,
    pub looked_up_at: Timestamp,
}

/// The geocoding cache in memory.
#[derive(Debug, Clone, Default)]
pub struct MemoryVenues {
    pub lookups: BTreeMap<String, Lookup>,
}

impl VenueCache for MemoryVenues {
    fn known(&mut self) -> Result<BTreeMap<String, Option<Coordinates>>, StoreError> {
        Ok(self
            .lookups
            .iter()
            .map(|(query, lookup)| (query.clone(), lookup.coordinates))
            .collect())
    }

    fn countries(&mut self) -> Result<BTreeMap<String, Option<String>>, StoreError> {
        Ok(self
            .lookups
            .iter()
            .map(|(query, lookup)| (query.clone(), lookup.country.clone()))
            .collect())
    }

    fn put(
        &mut self,
        query: &str,
        place: Option<&Place>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let lookup = Lookup {
            coordinates: place.map(|place| place.coordinates),
            country: Some(place.map_or_else(String::new, |place| place.country.clone())),
            looked_up_at: now,
        };
        self.lookups.insert(query.to_owned(), lookup);
        Ok(())
    }
}
