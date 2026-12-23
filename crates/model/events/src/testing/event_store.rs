/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:09.006365
+ Revised: 	2026/12/15 15:19:09.006365
*/

//! The event store in memory, kept as the database keeps it: rows in the order stored, changes with the moment
//! they were detected.

use crate::ports::{DatedChange, EventStore};
use bounty_board_core::diff::{Diff, Match, StoredPage, StoredRegional};
use bounty_board_core::events::{EventPage, FieldChange, Regional};
use bounty_board_core::store::StoreError;
use bounty_board_core::tracking::{TrackedPage, TrackedRegional};
use jiff::Timestamp;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
struct PageRow {
    page: EventPage,
    first_seen: Timestamp,
    removed_at: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq)]
struct RegionalRow {
    regional: Regional,
    first_seen: Timestamp,
    removed_at: Option<Timestamp>,
}

/// Event pages and tournaments with their change history.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MemoryEventStore {
    pages: Vec<PageRow>,
    page_changes: Vec<(String, Timestamp, FieldChange)>,
    regionals: BTreeMap<i64, RegionalRow>,
    regional_changes: Vec<(i64, Timestamp, FieldChange)>,
}

impl MemoryEventStore {
    /// Stores a tournament first seen at `first_seen` (seeding a test); returns its ID.
    pub fn add_regional(&mut self, regional: Regional, first_seen: Timestamp) -> i64 {
        let id = self.regionals.keys().next_back().map_or(1, |last| last + 1);
        let row = RegionalRow {
            regional,
            first_seen,
            removed_at: None,
        };
        self.regionals.insert(id, row);
        id
    }

    fn page(&mut self, url: &str) -> Result<&mut PageRow, StoreError> {
        self.pages
            .iter_mut()
            .find(|row| row.page.url == url)
            .ok_or_else(|| StoreError::Missing(format!("event page {url}")))
    }

    fn regional(&mut self, id: i64) -> Result<&mut RegionalRow, StoreError> {
        self.regionals
            .get_mut(&id)
            .ok_or_else(|| StoreError::Missing(format!("tournament {id}")))
    }

    fn match_regional(
        &mut self,
        found: &Match<i64, Regional>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let row = self.regional(found.key)?;
        row.regional = found.value.clone();
        row.removed_at = None;
        let dated = found
            .changes
            .iter()
            .map(|change| (found.key, now, change.clone()));
        self.regional_changes.extend(dated);
        Ok(())
    }
}

/// The newest first, the later stored first among equals (the database's `detected_at DESC, id DESC`).
fn newest_first<K: PartialEq>(
    changes: &[(K, Timestamp, FieldChange)],
    key: &K,
) -> Vec<DatedChange> {
    let mut found: Vec<DatedChange> = changes
        .iter()
        .filter(|(of, _, _)| of == key)
        .map(|(_, at, change)| (*at, change.clone()))
        .rev()
        .collect();
    found.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    found
}

fn latest<K: PartialEq>(changes: &[(K, Timestamp, FieldChange)], key: &K) -> Option<Timestamp> {
    changes
        .iter()
        .filter(|(of, _, _)| of == key)
        .map(|(_, at, _)| *at)
        .max()
}

impl EventStore for MemoryEventStore {
    fn is_empty(&mut self) -> Result<bool, StoreError> {
        Ok(self.pages.is_empty())
    }

    fn stored_pages(&mut self) -> Result<BTreeMap<String, StoredPage>, StoreError> {
        Ok(self
            .pages
            .iter()
            .map(|row| {
                let stored = StoredPage {
                    page: row.page.clone(),
                    removed: row.removed_at.is_some(),
                };
                (row.page.url.clone(), stored)
            })
            .collect())
    }

    fn apply_page_diff(
        &mut self,
        diff: &Diff<String, EventPage>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        for page in &diff.added {
            let row = PageRow {
                page: page.clone(),
                first_seen: now,
                removed_at: None,
            };
            self.pages.push(row);
        }
        for found in &diff.matched {
            let row = self.page(&found.key)?;
            row.page = found.value.clone();
            row.removed_at = None;
            self.add_page_changes(&found.key, &found.changes, now)?;
        }
        for url in &diff.removed {
            self.page(url)?.removed_at = Some(now);
        }
        Ok(())
    }

    fn pages(&mut self) -> Result<Vec<TrackedPage>, StoreError> {
        Ok(self
            .pages
            .iter()
            .map(|row| TrackedPage {
                page: row.page.clone(),
                first_seen: row.first_seen,
                removed_at: row.removed_at,
                last_changed_at: latest(&self.page_changes, &row.page.url),
            })
            .collect())
    }

    fn add_page_changes(
        &mut self,
        url: &str,
        changes: &[FieldChange],
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let dated = changes
            .iter()
            .map(|change| (url.to_owned(), now, change.clone()));
        self.page_changes.extend(dated);
        Ok(())
    }

    fn page_changes(&mut self, url: &str) -> Result<Vec<DatedChange>, StoreError> {
        Ok(newest_first(&self.page_changes, &url.to_owned()))
    }

    fn stored_regionals(&mut self, page_url: &str) -> Result<Vec<StoredRegional>, StoreError> {
        Ok(self
            .regionals
            .iter()
            .filter(|(_, row)| row.regional.page_url == page_url)
            .map(|(id, row)| StoredRegional {
                id: *id,
                regional: row.regional.clone(),
                removed: row.removed_at.is_some(),
            })
            .collect())
    }

    fn apply_regional_diff(
        &mut self,
        diff: &Diff<i64, Regional>,
        now: Timestamp,
    ) -> Result<Vec<i64>, StoreError> {
        let added = diff
            .added
            .iter()
            .map(|regional| self.add_regional(regional.clone(), now))
            .collect();
        for found in &diff.matched {
            self.match_regional(found, now)?;
        }
        for id in &diff.removed {
            self.regional(*id)?.removed_at = Some(now);
        }
        Ok(added)
    }

    fn regionals(&mut self) -> Result<Vec<TrackedRegional>, StoreError> {
        Ok(self
            .regionals
            .iter()
            .map(|(id, row)| TrackedRegional {
                id: *id,
                regional: row.regional.clone(),
                first_seen: row.first_seen,
                removed_at: row.removed_at,
                last_changed_at: latest(&self.regional_changes, id),
            })
            .collect())
    }

    fn last_change(
        &mut self,
        regional_id: i64,
        field: &str,
    ) -> Result<Option<Timestamp>, StoreError> {
        Ok(self
            .regional_changes
            .iter()
            .filter(|(id, _, change)| *id == regional_id && change.field == field)
            .map(|(_, at, _)| *at)
            .max())
    }

    fn changes(&mut self, regional_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        Ok(newest_first(&self.regional_changes, &regional_id))
    }
}
