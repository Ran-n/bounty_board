/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:56:59.464796
+ Revised: 	2026/12/23 15:00:14.577287
*/

//! Change detection between what is stored and what was just scraped.
//!
//! Regionals have no ID on the site, so identity is inferred in tiers, per page:
//!
//! 1. same organizer + date + venue: the same event;
//! 2. same organizer + venue: the date moved;
//! 3. same organizer + date: the venue moved.
//!
//! A removed event is not paired by tier 2 with a scraped one that starts after it ended: that is the next
//! edition (last year's event at the same venue), reported as new, not as the old one coming back with a new date.
//!
//! Whatever is left over is new (scraped side) or removed (stored side). A stored event that was marked removed
//! and matches again is reported as restored.

use crate::dates::parse_date_range;
use crate::events::{EventPage, FieldChange, Regional, TrackedFields, normalize};
mod pairing;

use pairing::{Pools, by_key};

/// A stored tournament: its ID, what was last read, and whether it is marked removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRegional {
    pub id: i64,
    pub regional: Regional,
    pub removed: bool,
}

/// A stored event page, and whether it is marked removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPage {
    pub page: EventPage,
    pub removed: bool,
}

/// A stored item found again: its key, what was read now, the fields that changed, and whether it was marked
/// removed (it is back).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match<K, V> {
    pub key: K,
    pub value: V,
    pub changes: Vec<FieldChange>,
    pub restored: bool,
}

/// What a read changed: items new to the store, stored items found again, and the keys of stored items gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff<K, V> {
    pub added: Vec<V>,
    pub matched: Vec<Match<K, V>>,
    pub removed: Vec<K>,
}

impl<K, V> Default for Diff<K, V> {
    fn default() -> Self {
        Self {
            added: Vec::new(),
            matched: Vec::new(),
            removed: Vec::new(),
        }
    }
}

impl<K, V> Diff<K, V> {
    /// The matches with at least one changed field.
    pub fn changed(&self) -> Vec<&Match<K, V>> {
        self.matched
            .iter()
            .filter(|m| !m.changes.is_empty())
            .collect()
    }

    /// The matches that were marked removed and are back.
    pub fn restored(&self) -> Vec<&Match<K, V>> {
        self.matched.iter().filter(|m| m.restored).collect()
    }
}

/// The tracked fields whose values differ between `old` and `new`, in the fields' order.
pub fn field_changes<T: TrackedFields>(old: &T, new: &T) -> Vec<FieldChange> {
    old.tracked_fields()
        .into_iter()
        .zip(new.tracked_fields())
        .filter(|((_, was), (_, now))| was != now)
        .map(|((name, was), (_, now))| FieldChange::new(name, was, now))
        .collect()
}

type Tier = fn(&Regional) -> Vec<String>;

const TIERS: [Tier; 3] = [
    |r| {
        vec![
            normalize(&r.organizer),
            normalize(&r.date_text),
            normalize(&r.venue),
        ]
    },
    |r| vec![normalize(&r.organizer), normalize(&r.venue)],
    |r| vec![normalize(&r.organizer), normalize(&r.date_text)],
];

/// The tournaments of one page as stored, against those just read from it.
pub fn diff_regionals(stored: &[StoredRegional], scraped: &[Regional]) -> Diff<i64, Regional> {
    let mut result = Diff::default();
    let mut stored_pool: Vec<&StoredRegional> = stored.iter().collect();
    // Those listed until now pair first: an old removed row with the same key would come back in their place.
    stored_pool.sort_by_key(|stored| stored.removed);
    let mut scraped_pool: Vec<&Regional> = scraped.iter().collect();
    for (tier, key) in TIERS.into_iter().enumerate() {
        let compatible = if tier == 1 {
            not_previous_edition
        } else {
            any_pair
        };
        let pools = Pools {
            left: &mut stored_pool,
            right: &mut scraped_pool,
        };
        for (old, new) in pools.pair(|s| key(&s.regional), key, compatible) {
            result.matched.push(Match {
                key: old.id,
                value: new.clone(),
                changes: field_changes(&old.regional, new),
                restored: old.removed,
            });
        }
    }
    result.added = scraped_pool.into_iter().cloned().collect();
    result.removed = stored_pool
        .into_iter()
        .filter(|s| !s.removed)
        .map(|s| s.id)
        .collect();
    result
}

/// The event pages as stored, against those just read, both by URL. A URL given twice counts once, with its last
/// value, in the place it was first given (as a Python dict built from them).
pub fn diff_pages(stored: &[StoredPage], scraped: &[EventPage]) -> Diff<String, EventPage> {
    let stored = by_key(stored, |s| s.page.url.as_str());
    let scraped = by_key(scraped, |p| p.url.as_str());
    let mut result = Diff::default();
    for page in &scraped {
        match stored.iter().find(|s| s.page.url == page.url) {
            None => result.added.push((*page).clone()),
            Some(old) => result.matched.push(Match {
                key: page.url.clone(),
                value: (*page).clone(),
                changes: field_changes(&old.page, *page),
                restored: old.removed,
            }),
        }
    }
    result.removed = stored
        .iter()
        .filter(|s| !s.removed && scraped.iter().all(|p| p.url != s.page.url))
        .map(|s| s.page.url.clone())
        .collect();
    result
}

fn any_pair(_old: &StoredRegional, _new: &Regional) -> bool {
    true
}

/// False when `old` is a removed event whose dates were over before `new` starts; unreadable dates pair.
fn not_previous_edition(old: &StoredRegional, new: &Regional) -> bool {
    if !old.removed {
        return true;
    }
    let (was, now) = (
        parse_date_range(&old.regional.date_text),
        parse_date_range(&new.date_text),
    );
    match (was, now) {
        (Some(was), Some(now)) => now.start <= was.end,
        _ => true,
    }
}
