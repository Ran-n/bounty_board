/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.085514
+ Revised: 	2026/12/15 15:07:05.085514
*/

//! Store events: tournaments local game stores list on Bandai TCG+ (Store Tournaments, Store Championships, Extra
//! Grand Battles for stores, ...).
//!
//! Unlike Regionals these come with a stable ID, an exact start time, map coordinates and an entry fee, so
//! identity is the ID and nothing is guessed from text. Changes are tracked field by field in display form
//! ([`crate::fields`]), so a change record reads the same as what the user saw.

use bounty_board_core::geo::{Coordinates, distance_km};
use bounty_board_core::money::Money;
use bounty_board_core::store_event_kinds::store_event_kind;
use jiff::{Timestamp, ZonedDateTime};

/// The page of a store event on the TCG+ website; `{}` is its ID.
pub const TCG_PLUS_EVENT_URL: &str = "https://www.bandai-tcg-plus.com/event/{}";

/// One store event as TCG+ lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreEvent {
    /// TCG+ event ID.
    pub id: i64,
    /// TCG+ organizer ID.
    pub store_id: i64,
    pub store_name: String,
    /// Event series title, e.g. "[October 2026] OP Store Tournament Event".
    pub series: String,
    /// In the store's own time zone. Equal to another start at the same instant, whatever the zone (as an aware
    /// Python datetime).
    pub starts_at: ZonedDateTime,
    pub address: String,
    pub coordinates: Option<Coordinates>,
    pub entry_fee: Option<Money>,
    /// `None` when the store hides it.
    pub capacity: Option<i64>,
    /// Places are drawn by lottery instead of first come, first served.
    pub lottery: bool,
    pub registration_opens_at: Option<Timestamp>,
    pub cancelled: bool,
    /// The store's website or social page, when it gives one.
    pub store_link: String,
    /// When the store created the event on TCG+.
    pub listed_at: Option<Timestamp>,
}

impl StoreEvent {
    /// The event's page on the TCG+ website.
    pub fn link(&self) -> String {
        TCG_PLUS_EVENT_URL.replace("{}", &self.id.to_string())
    }

    /// Event type read from the series title (see `STORE_EVENT_KINDS` in core).
    pub fn kind(&self) -> String {
        store_event_kind(&self.series)
    }
}

/// A store event as stored, and whether it is marked removed.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredStoreEvent {
    pub event: StoreEvent,
    pub removed: bool,
}

/// A store event with its history.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackedStoreEvent {
    pub event: StoreEvent,
    pub first_seen: Timestamp,
    pub removed_at: Option<Timestamp>,
    pub last_changed_at: Option<Timestamp>,
}

/// What one search returned. `complete` is false when it was cut short (too many pages).
#[derive(Debug, Clone, PartialEq)]
pub struct StoreListing {
    pub events: Vec<StoreEvent>,
    pub complete: bool,
}

impl Default for StoreListing {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            complete: true,
        }
    }
}

/// How far the event is from `origin`, in km; `None` when either has no place.
pub fn distance_from(origin: Option<Coordinates>, event: &StoreEvent) -> Option<f64> {
    Some(distance_km(origin?, event.coordinates?))
}
