/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:02:57.954052
+ Revised: 	2026/12/21 02:02:57.954052
*/

//! The tournaments and store events of the Map tab's tests, as the Python tests' `seeded` and `stocked` worlds have
//! them: Porto (10 October), Bordeaux (7-8 November) and Sydney (20 October, Oceania); Dragon Cards near home and
//! Hobby Port in town. The clock stands at 2026-10-04 10:00 UTC.

use bounty_board_check::{RegionalView, StoreEventView};
use bounty_board_core::{
    dates::parse_date_range,
    events::Regional,
    geo::Coordinates,
    testing::{regional, start},
};
use bounty_board_stores::{
    StoreEvent,
    testing::{NEAR, TOWN, store_event},
};
use jiff::{Timestamp, civil::Date};
use std::collections::BTreeSet;

/// The tests' day.
pub fn today() -> Date {
    jiff::civil::date(2026, 10, 4)
}

pub fn now() -> Timestamp {
    start()
}

pub const PORTO: Coordinates = Coordinates {
    latitude: 41.15,
    longitude: -8.61,
};
pub const BORDEAUX: Coordinates = Coordinates {
    latitude: 44.84,
    longitude: -0.58,
};
pub const SYDNEY: Coordinates = Coordinates {
    latitude: -33.87,
    longitude: 151.21,
};

/// The language of the words the tests compare.
pub fn english() {
    bounty_board_i18n::choose("en");
}

/// A tournament the board would show.
pub fn tournament(id: i64, changed: Regional, at: Option<Coordinates>) -> RegionalView {
    RegionalView {
        id,
        span: parse_date_range(&changed.date_text),
        regional: changed,
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
        registration_opens_at: None,
        coordinates: at,
        distance_km: None,
        price: None,
        prizes: Vec::new(),
        prize_pictures: Vec::new(),
        tournament: "Regional".to_owned(),
        country: String::new(),
        going: BTreeSet::new(),
    }
}

/// `organizer`'s tournament on `date_text` at `venue`.
pub fn held(organizer: &str, date_text: &str, venue: &str) -> Regional {
    Regional {
        organizer: organizer.to_owned(),
        date_text: date_text.to_owned(),
        venue: venue.to_owned(),
        ..regional()
    }
}

/// Soon (1) in Porto, Later (2) in Bordeaux and Far (3) in Sydney, each where it is.
pub fn seeded() -> Vec<RegionalView> {
    let far = Regional {
        region: "Oceania".to_owned(),
        ..held("Far", "October 20, 2026", "Sydney, Australia")
    };
    vec![
        tournament(
            1,
            held("Soon", "October 10, 2026", "Porto, Portugal"),
            Some(PORTO),
        ),
        tournament(
            2,
            held("Later", "November 7-8, 2026", "Bordeaux, France"),
            Some(BORDEAUX),
        ),
        tournament(3, far, Some(SYDNEY)),
    ]
}

/// `event` as the board lists it.
pub fn listed(event: StoreEvent) -> StoreEventView {
    StoreEventView {
        event,
        distance_km: Some(1.3),
        favourite: false,
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
    }
}

/// Dragon Cards (two events, one cancelled) near home, Hobby Port in town, and a store without coordinates.
pub fn stocked() -> Vec<StoreEventView> {
    let later = store_event(2);
    let later = StoreEvent {
        starts_at: later
            .starts_at
            .checked_add(jiff::SignedDuration::from_hours(7 * 24))
            .expect("in range"),
        ..later
    };
    let events = [
        store_event(1),
        later,
        StoreEvent {
            cancelled: true,
            ..store_event(3)
        },
        StoreEvent {
            store_id: 30,
            store_name: "Hobby Port".to_owned(),
            coordinates: Some(TOWN),
            ..store_event(4)
        },
        StoreEvent {
            store_id: 50,
            store_name: "Nowhere".to_owned(),
            coordinates: None,
            ..store_event(5)
        },
    ];
    events.into_iter().map(listed).collect()
}

/// Dragon Cards' place.
pub const DRAGON: Coordinates = NEAR;
