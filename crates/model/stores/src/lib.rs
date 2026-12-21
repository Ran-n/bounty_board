/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.400635
+ Revised: 	2026/12/20 15:29:46.025209
*/

//! Store events from TCG+: listings and their changes, venues and distances, event details, and venue geocoding
//! (the `StoreEventSource`, `StoreEventDetailSource`, `Geocoder`, `StoreEventStore` and `VenueCache` ports).

pub mod changes;
pub mod details;
pub mod fields;
pub mod geocode_venues;
pub mod listed;
pub mod open_details;
pub mod page_reads;
pub mod page_text;
pub mod pages;
pub mod ports;
pub mod store_events;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use changes::{diff_store_events, store_event_changes};
pub use details::{EventStatus, LoggedChange, StoreEventDetails};
pub use fields::{STORE_EVENT_FIELDS, fee_text, shown_value, stored_fields};
pub use geocode_venues::{GeocodeVenues, HomeError};
pub use listed::Listed;
pub use page_reads::{COUNT_FRESH_FOR, PageReads, ReadProblem};
pub use page_text::{Badge, Entrants, Fact, More, PageWords, Summary, Tone, page_words};
pub use pages::{FRESH_FOR, StoreEventPages};
pub use ports::{
    GeocodeError, Geocoder, StoreEventDetailSource, StoreEventSource, StoreEventStore, StoreEvents,
    StoreSearch, TournamentVenues, VenueCache, Venues,
};
pub use store_events::{
    StoreEvent, StoreListing, StoredStoreEvent, TCG_PLUS_EVENT_URL, TrackedStoreEvent,
    distance_from,
};

/// The log target of this crate.
const TARGET: &str = "bounty_board::stores";
