/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.066120
+ Revised: 	2026/12/23 15:00:21.782935
*/

//! Store events (Bandai TCG+), their stores and change history (Python's `SqlStoreEventStore`).

mod rows;

use super::{DatedChange, History, change_one, dated_changes, exec, latest, rows};
use crate::Work;
use crate::time::Utc;
use bounty_board_core::diff::Diff;
use bounty_board_core::store::StoreError;
use bounty_board_stores::ports::StoreEventStore;
use bounty_board_stores::store_events::{StoreEvent, StoredStoreEvent, TrackedStoreEvent};
use jiff::Timestamp;
use rows::{EVENT, add_event, event, update_event};
use rusqlite::{Connection, params};
use std::collections::BTreeMap;

const ADD_CHANGE: &str = "INSERT INTO store_event_change (event_id, field, old_value, new_value, detected_at) \
     VALUES (?1, ?2, ?3, ?4, ?5)";

impl StoreEventStore for Work {
    fn stored(&mut self) -> Result<BTreeMap<i64, StoredStoreEvent>, StoreError> {
        let sql = format!(
            "SELECT {EVENT}, removed_at IS NOT NULL FROM store_event JOIN store ON store.id = store_event.store_id"
        );
        let found = rows(self.reading(), &sql, [], |row| {
            Ok((event(row), row.get::<_, bool>(17)?))
        })?;
        found
            .into_iter()
            .map(|(read, removed)| {
                let event = read?;
                Ok((event.id, StoredStoreEvent { event, removed }))
            })
            .collect()
    }

    fn apply_diff(
        &mut self,
        diff: &Diff<i64, StoreEvent>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let connection = self.writing()?;
        // Read while the PC's clock was ahead: left there, the read before this one would stay in the future.
        exec(
            connection,
            "UPDATE store_event SET last_seen = ?1 WHERE last_seen > ?1",
            params![Utc(now)],
        )?;
        put_stores(connection, diff)?;
        for added in &diff.added {
            add_event(connection, added, now)?;
        }
        for found in &diff.matched {
            update_event(connection, found.key, &found.value, now)?;
            History {
                sql: ADD_CHANGE,
                owner: &found.key,
            }
            .add(connection, &found.changes, now)?;
        }
        for id in &diff.removed {
            change_one(
                connection,
                "UPDATE store_event SET removed_at = ?1 WHERE id = ?2",
                params![Utc(now), id],
                || format!("store event {id}"),
            )?;
        }
        Ok(())
    }

    fn tracked(&mut self) -> Result<Vec<TrackedStoreEvent>, StoreError> {
        let sql = format!(
            "SELECT {EVENT}, first_seen, removed_at, changed.at FROM store_event \
             JOIN store ON store.id = store_event.store_id LEFT OUTER JOIN \
             (SELECT event_id, max(detected_at) AS at FROM store_event_change GROUP BY event_id) AS changed \
             ON changed.event_id = store_event.id ORDER BY store_event.starts_at, store_event.id"
        );
        let found = rows(self.reading(), &sql, [], |row| {
            let first_seen = row.get::<_, Utc>(17)?.0;
            let removed_at = row.get::<_, Option<Utc>>(18)?.map(|at| at.0);
            let last_changed_at = row.get::<_, Option<Utc>>(19)?.map(|at| at.0);
            Ok((event(row), first_seen, removed_at, last_changed_at))
        })?;
        found
            .into_iter()
            .map(|(read, first_seen, removed_at, last_changed_at)| {
                Ok(TrackedStoreEvent {
                    event: read?,
                    first_seen,
                    removed_at,
                    last_changed_at,
                })
            })
            .collect()
    }

    fn last_sync(&mut self) -> Result<Option<Timestamp>, StoreError> {
        latest(self.reading(), "SELECT max(last_seen) FROM store_event", [])
    }

    fn last_change(&mut self, event_id: i64, field: &str) -> Result<Option<Timestamp>, StoreError> {
        latest(
            self.reading(),
            "SELECT max(detected_at) FROM store_event_change WHERE event_id = ?1 AND field = ?2",
            params![event_id, field],
        )
    }

    fn changes(&mut self, event_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        dated_changes(
            self.reading(),
            "SELECT detected_at, field, old_value, new_value FROM store_event_change WHERE event_id = ?1 \
             ORDER BY detected_at DESC, id DESC",
            event_id,
        )
    }

    fn store_names(&mut self) -> Result<BTreeMap<i64, String>, StoreError> {
        let found = rows(self.reading(), "SELECT id, name FROM store", [], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        Ok(found.into_iter().collect())
    }
}

/// Writes each store the diff's events run at once, with its newest name and link (the last event read wins), in
/// the order first met: a store runs many events.
fn put_stores(connection: &Connection, diff: &Diff<i64, StoreEvent>) -> Result<(), StoreError> {
    let read = diff
        .added
        .iter()
        .chain(diff.matched.iter().map(|m| &m.value));
    let mut stores: Vec<&StoreEvent> = Vec::new();
    for event in read {
        match stores
            .iter_mut()
            .find(|known| known.store_id == event.store_id)
        {
            Some(known) => *known = event,
            None => stores.push(event),
        }
    }
    let sql = "INSERT INTO store (id, name, link) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET \
         name = excluded.name, link = excluded.link WHERE name IS NOT excluded.name OR link IS NOT excluded.link";
    stores.into_iter().try_for_each(|e| {
        exec(
            connection,
            sql,
            params![e.store_id, e.store_name, e.store_link],
        )
    })
}
