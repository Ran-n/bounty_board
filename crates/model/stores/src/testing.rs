/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.302559
+ Revised: 	2026/12/15 15:07:05.302559
*/

//! In-memory fakes of this crate's ports and the shared test values (`tests/fakes.py`'s part for the stores), for
//! the tests of this crate and the crates above it (feature `test-support`). The repositories in memory are in
//! [`memory`], the fake sources and geocoder in `sources`.

pub mod memory;
mod sources;

pub use sources::{FakeGeocoder, FakeStoreEventDetails, FakeStoreSource};

use crate::details::{EventStatus, StoreEventDetails};
use crate::store_events::StoreEvent;
use bounty_board_core::geo::Coordinates;
use bounty_board_core::money::Money;
use bounty_board_settings::HomeLocation;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The time zone of the fake stores.
pub const MADRID: &str = "Europe/Madrid";
/// About 1.3 km from [`home`].
pub const NEAR: Coordinates = Coordinates {
    latitude: 42.2310,
    longitude: -8.7120,
};
/// About 22 km from [`home`] (Pontevedra).
pub const TOWN: Coordinates = Coordinates {
    latitude: 42.4300,
    longitude: -8.6440,
};
/// About 127 km from [`home`] (A Coruña).
pub const FAR: Coordinates = Coordinates {
    latitude: 43.3623,
    longitude: -8.4115,
};

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The fakes' home: Vigo.
pub fn home() -> HomeLocation {
    HomeLocation {
        label: "Vigo, Spain".to_owned(),
        latitude: Some(42.2406),
        longitude: Some(-8.7207),
    }
}

/// Five euros, the fake events' entry fee.
pub fn five_euros() -> Money {
    Money::new(500, "EUR")
}

/// The Madrid time zone.
pub fn madrid() -> TimeZone {
    TimeZone::get(MADRID).unwrap_or_else(|error| panic!("the bundled time zones: {error}"))
}

/// `wall` on Madrid's clock.
pub fn in_madrid(wall: DateTime) -> ZonedDateTime {
    wall.to_zoned_datetime(madrid())
        .unwrap_or_else(|error| panic!("{wall} in Madrid: {error}"))
}

/// `wall` in UTC.
pub fn utc(wall: DateTime) -> Timestamp {
    wall.to_zoned_datetime(TimeZone::UTC)
        .unwrap_or_else(|error| panic!("{wall} in UTC: {error}"))
        .timestamp()
}

/// A store event as the fakes build it (`store_event()` in Python): change fields with struct update syntax.
pub fn store_event(event_id: i64) -> StoreEvent {
    StoreEvent {
        id: event_id,
        store_id: 7,
        store_name: "Dragon Cards".to_owned(),
        series: "[October 2026] OP Store Tournament Event".to_owned(),
        starts_at: in_madrid(DateTime::constant(2026, 10, 10, 17, 0, 0, 0)),
        address: "Rúa do Príncipe 1, 36202 Vigo".to_owned(),
        coordinates: Some(NEAR),
        entry_fee: Some(five_euros()),
        capacity: Some(16),
        lottery: false,
        registration_opens_at: None,
        cancelled: false,
        store_link: "https://dragon.test".to_owned(),
        listed_at: None,
    }
}

/// An event page as the fakes build it (`store_event_details()` in Python): change fields with struct update
/// syntax.
pub fn store_event_details(event_id: i64) -> StoreEventDetails {
    StoreEventDetails {
        event_id,
        status: EventStatus::Accepting,
        applicants: 5,
        capacity: Some(16),
        full: false,
        lottery: false,
        registration_opens_at: Some(utc(DateTime::constant(2026, 9, 1, 17, 0, 0, 0))),
        registration_closes_at: None,
        formats: vec!["Constructed : Standard Regulation".to_owned()],
        team_size: 1,
        conditions: "Themed Battle: Four Emperors leaders only".to_owned(),
        notes: "Doors open 30 minutes early".to_owned(),
        description: "For more information, see the official website.".to_owned(),
        phone: "986 000 000".to_owned(),
        banner_url: String::new(),
        identity_check: false,
        at_store_only: false,
        changes: Vec::new(),
        read_at: None,
    }
}
