/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:04.959756
+ Revised: 	2026/12/15 15:07:04.959756
*/

//! Ports: where store events come from (Bandai TCG+) and the full page of one, turning a place description into
//! coordinates, and the repositories of store events and looked-up venues (with the accessors a unit of work
//! gives them through, as `model/core`'s `Runs`).

use crate::details::StoreEventDetails;
use crate::store_events::{StoreEvent, StoreListing, StoredStoreEvent, TrackedStoreEvent};
use bounty_board_core::diff::Diff;
use bounty_board_core::events::FieldChange;
use bounty_board_core::failures::SourceError;
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_core::store::StoreError;
use jiff::Timestamp;
use jiff::civil::Date;
use std::collections::BTreeMap;

/// One search of store events: within `radius_km` of `centre`, starting between the two days.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StoreSearch {
    pub centre: Coordinates,
    pub radius_km: i64,
    pub first_day: Date,
    pub last_day: Date,
}

/// Port: where store events are listed.
pub trait StoreEventSource: Send + Sync {
    /// The store events `search` asks for. The result may include events a little farther away; callers
    /// measure the distance. `Err` when the service can't be read.
    fn search(&self, search: &StoreSearch) -> Result<StoreListing, SourceError>;
}

/// Port: the full page of one store event.
pub trait StoreEventDetailSource: Send + Sync {
    /// Everything TCG+ shows on one event's page; `Err` when it can't be read.
    fn details(&self, event_id: i64) -> Result<StoreEventDetails, SourceError>;
}

/// The geocoding service could not be reached or answered with an error. The text is for the log and never
/// names the place asked about (it can be the user's home).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct GeocodeError(pub String);

/// Port: a place description turned into coordinates and its country.
pub trait Geocoder: Send + Sync {
    /// Where `query` is, or `None` when nothing matches.
    fn locate(&self, query: &str) -> Result<Option<Place>, GeocodeError>;
}

/// Port: the store events kept, their stores and their change history.
pub trait StoreEventStore {
    /// Every stored event by TCG+ ID, and whether it is marked removed.
    fn stored(&mut self) -> Result<BTreeMap<i64, StoredStoreEvent>, StoreError>;

    /// Stores a search's outcome: new events, events read again (with their changes; a removed one is back) and
    /// events gone, all at `now`.
    fn apply_diff(
        &mut self,
        diff: &Diff<i64, StoreEvent>,
        now: Timestamp,
    ) -> Result<(), StoreError>;

    /// Every stored event with its history, by start, then ID.
    fn tracked(&mut self) -> Result<Vec<TrackedStoreEvent>, StoreError>;

    /// When the latest successful search was stored (`None` before the first).
    fn last_sync(&mut self) -> Result<Option<Timestamp>, StoreError>;

    /// When `field` of the event last changed.
    fn last_change(&mut self, event_id: i64, field: &str) -> Result<Option<Timestamp>, StoreError>;

    /// The event's changes, newest first.
    fn changes(&mut self, event_id: i64) -> Result<Vec<(Timestamp, FieldChange)>, StoreError>;

    /// Every known store's name by TCG+ organizer ID.
    fn store_names(&mut self) -> Result<BTreeMap<i64, String>, StoreError>;
}

/// Port: the geocoding cache, venue text to coordinates and country (or a remembered "not found").
pub trait VenueCache {
    /// Every looked-up venue; `None` marks a lookup that found nothing.
    fn known(&mut self) -> Result<BTreeMap<String, Option<Coordinates>>, StoreError>;

    /// Country code per looked-up venue: empty when the lookup gave none, `None` when never asked.
    fn countries(&mut self) -> Result<BTreeMap<String, Option<String>>, StoreError>;

    /// Remembers what looking `query` up found (`None`: nothing), at `now`.
    fn put(&mut self, query: &str, place: Option<&Place>, now: Timestamp)
    -> Result<(), StoreError>;
}

/// A unit of work with the store events (Python's `uow.store_events`).
pub trait StoreEvents {
    fn store_events(&mut self) -> &mut dyn StoreEventStore;
}

/// A unit of work with the geocoding cache (Python's `uow.venues`).
pub trait Venues {
    fn venues(&mut self) -> &mut dyn VenueCache;
}

/// A unit of work that knows the venues its stored tournaments name (Python read them from `uow.events`'s
/// tournaments; the tournaments' repository belongs to `model/events`, so the geocoding asks only for this).
pub trait TournamentVenues {
    /// The venue of every stored tournament, empty ones included, in any order.
    fn tournament_venues(&mut self) -> Result<Vec<String>, StoreError>;
}
