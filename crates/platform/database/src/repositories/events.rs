/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.569997
+ Revised: 	2026/12/16 04:46:17.736929
*/

//! Event pages and Regionals, with their change history (Python's `SqlEventStore`).

mod rows;

use super::{DatedChange, History, change_one, dated_changes, exec, latest, rows, value};
use crate::Work;
use crate::time::Utc;
use bounty_board_core::diff::{Diff, StoredPage, StoredRegional};
use bounty_board_core::events::{EventPage, FieldChange, Regional};
use bounty_board_core::store::StoreError;
use bounty_board_core::tracking::{TrackedPage, TrackedRegional};
use bounty_board_events::ports::EventStore;
use bounty_board_stores::ports::TournamentVenues;
use jiff::Timestamp;
use rows::{add_regional, page, regional, update_regional};
use rusqlite::params;
use std::collections::BTreeMap;

const ADD_PAGE: &str = "INSERT INTO event_page (url, title, kind, period, first_seen, last_seen) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?5)";
const PAGE: &str = "url, title, kind, period";
const REGIONAL: &str = "id, page_url, region, organizer, date_text, venue, link, registration_note";
const ADD_PAGE_CHANGE: &str = "INSERT INTO event_page_change (page_url, field, old_value, new_value, detected_at) \
     VALUES (?1, ?2, ?3, ?4, ?5)";
const ADD_REGIONAL_CHANGE: &str = "INSERT INTO regional_change (regional_id, field, old_value, new_value, detected_at) \
     VALUES (?1, ?2, ?3, ?4, ?5)";

impl EventStore for Work {
    fn is_empty(&mut self) -> Result<bool, StoreError> {
        let count: i64 = value(self.reading(), "SELECT count(*) FROM event_page", [])?;
        Ok(count == 0)
    }

    fn stored_pages(&mut self) -> Result<BTreeMap<String, StoredPage>, StoreError> {
        let sql = format!("SELECT {PAGE}, removed_at IS NOT NULL FROM event_page");
        let found = rows(self.reading(), &sql, [], |row| {
            Ok(StoredPage {
                page: page(row)?,
                removed: row.get(4)?,
            })
        })?;
        Ok(found.into_iter().map(|s| (s.page.url.clone(), s)).collect())
    }

    fn apply_page_diff(
        &mut self,
        diff: &Diff<String, EventPage>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let connection = self.writing()?;
        for page in &diff.added {
            let values = params![page.url, page.title, page.kind, page.period, Utc(now)];
            exec(connection, ADD_PAGE, values)?;
        }
        for found in &diff.matched {
            let page = &found.value;
            change_one(
                connection,
                "UPDATE event_page SET url = ?1, title = ?2, kind = ?3, period = ?4, last_seen = ?5, \
                 removed_at = NULL WHERE url = ?6",
                params![
                    page.url,
                    page.title,
                    page.kind,
                    page.period,
                    Utc(now),
                    found.key
                ],
                || format!("event page {}", found.key),
            )?;
            page_history(&found.key).add(connection, &found.changes, now)?;
        }
        for url in &diff.removed {
            change_one(
                connection,
                "UPDATE event_page SET removed_at = ?1 WHERE url = ?2",
                params![Utc(now), url],
                || format!("event page {url}"),
            )?;
        }
        Ok(())
    }

    fn pages(&mut self) -> Result<Vec<TrackedPage>, StoreError> {
        let sql = format!(
            "SELECT {PAGE}, first_seen, removed_at, changed.at FROM event_page LEFT OUTER JOIN \
             (SELECT page_url, max(detected_at) AS at FROM event_page_change GROUP BY page_url) AS changed \
             ON changed.page_url = event_page.url"
        );
        rows(self.reading(), &sql, [], |row| {
            Ok(TrackedPage {
                page: page(row)?,
                first_seen: row.get::<_, Utc>(4)?.0,
                removed_at: row.get::<_, Option<Utc>>(5)?.map(|at| at.0),
                last_changed_at: row.get::<_, Option<Utc>>(6)?.map(|at| at.0),
            })
        })
    }

    fn add_page_changes(
        &mut self,
        url: &str,
        changes: &[FieldChange],
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let connection = self.writing()?;
        page_history(&url).add(connection, changes, now)
    }

    fn page_changes(&mut self, url: &str) -> Result<Vec<DatedChange>, StoreError> {
        dated_changes(
            self.reading(),
            "SELECT detected_at, field, old_value, new_value FROM event_page_change WHERE page_url = ?1 \
             ORDER BY detected_at DESC, id DESC",
            url,
        )
    }

    fn stored_regionals(&mut self, page_url: &str) -> Result<Vec<StoredRegional>, StoreError> {
        let sql = format!(
            "SELECT {REGIONAL}, removed_at IS NOT NULL FROM regional WHERE page_url = ?1 ORDER BY id"
        );
        rows(self.reading(), &sql, [page_url], |row| {
            Ok(StoredRegional {
                id: row.get(0)?,
                regional: regional(row)?,
                removed: row.get(8)?,
            })
        })
    }

    fn apply_regional_diff(
        &mut self,
        diff: &Diff<i64, Regional>,
        now: Timestamp,
    ) -> Result<Vec<i64>, StoreError> {
        let connection = self.writing()?;
        let mut added = Vec::with_capacity(diff.added.len());
        for regional in &diff.added {
            add_regional(connection, regional, now)?;
            added.push(connection.last_insert_rowid());
        }
        for found in &diff.matched {
            update_regional(connection, found.key, &found.value, now)?;
            History {
                sql: ADD_REGIONAL_CHANGE,
                owner: &found.key,
            }
            .add(connection, &found.changes, now)?;
        }
        for id in &diff.removed {
            change_one(
                connection,
                "UPDATE regional SET removed_at = ?1 WHERE id = ?2",
                params![Utc(now), id],
                || format!("tournament {id}"),
            )?;
        }
        Ok(added)
    }

    fn regionals(&mut self) -> Result<Vec<TrackedRegional>, StoreError> {
        let sql = format!(
            "SELECT {REGIONAL}, first_seen, removed_at, changed.at FROM regional LEFT OUTER JOIN \
             (SELECT regional_id, max(detected_at) AS at FROM regional_change GROUP BY regional_id) AS changed \
             ON changed.regional_id = regional.id ORDER BY regional.id"
        );
        rows(self.reading(), &sql, [], |row| {
            Ok(TrackedRegional {
                id: row.get(0)?,
                regional: regional(row)?,
                first_seen: row.get::<_, Utc>(8)?.0,
                removed_at: row.get::<_, Option<Utc>>(9)?.map(|at| at.0),
                last_changed_at: row.get::<_, Option<Utc>>(10)?.map(|at| at.0),
            })
        })
    }

    fn last_change(
        &mut self,
        regional_id: i64,
        field: &str,
    ) -> Result<Option<Timestamp>, StoreError> {
        latest(
            self.reading(),
            "SELECT max(detected_at) FROM regional_change WHERE regional_id = ?1 AND field = ?2",
            params![regional_id, field],
        )
    }

    fn changes(&mut self, regional_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        dated_changes(
            self.reading(),
            "SELECT detected_at, field, old_value, new_value FROM regional_change WHERE regional_id = ?1 \
             ORDER BY detected_at DESC, id DESC",
            regional_id,
        )
    }
}

fn page_history<'a>(url: &'a dyn rusqlite::ToSql) -> History<'a> {
    History {
        sql: ADD_PAGE_CHANGE,
        owner: url,
    }
}

impl TournamentVenues for Work {
    fn tournament_venues(&mut self) -> Result<Vec<String>, StoreError> {
        rows(self.reading(), "SELECT venue FROM regional", [], |row| {
            row.get(0)
        })
    }
}
