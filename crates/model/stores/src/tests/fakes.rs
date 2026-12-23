/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.436411
+ Revised: 	2026/12/15 15:07:05.436411
*/

//! The fakes and values of `testing` behave as `tests/fakes.py`'s, and the listing and distance helpers.

use crate::details::StoreEventDetails;
use crate::ports::{GeocodeError, Geocoder, StoreEventDetailSource, StoreEventSource, StoreSearch};
use crate::store_events::{StoreListing, distance_from};
use crate::testing::{
    FAR, FakeGeocoder, FakeStoreEventDetails, FakeStoreSource, NEAR, TOWN, home, store_event,
    store_event_details,
};
use bounty_board_core::failures::SourceError;
use bounty_board_settings::home_of;
use bounty_board_settings::preferences::Settings;
use jiff::civil::date;

#[test]
fn unit_distances_are_measured_from_home_and_need_both_places() {
    let settings = Settings {
        home: home(),
        ..Settings::default()
    };
    let origin = home_of(&settings);
    let near = distance_from(origin, &store_event(1)).expect("a distance");
    assert!((1.0..1.6).contains(&near), "{near}");
    let at = |place| crate::StoreEvent {
        coordinates: Some(place),
        ..store_event(1)
    };
    let town = distance_from(origin, &at(TOWN)).expect("a distance");
    let far = distance_from(origin, &at(FAR)).expect("a distance");
    assert!(
        (20.0..25.0).contains(&town) && (120.0..135.0).contains(&far),
        "{town} {far}"
    );
    assert_eq!(distance_from(None, &store_event(1)), None);
    let nowhere = crate::StoreEvent {
        coordinates: None,
        ..store_event(1)
    };
    assert_eq!(distance_from(origin, &nowhere), None);
    assert_eq!(store_event(1).coordinates, Some(NEAR));
}

#[test]
fn unit_a_listing_is_complete_unless_cut_short() {
    let listing = StoreListing::default();
    assert!(listing.complete && listing.events.is_empty());
}

#[test]
fn unit_the_fake_search_records_and_answers() {
    let source = FakeStoreSource::default();
    let search = StoreSearch {
        centre: NEAR,
        radius_km: 25,
        first_day: date(2026, 10, 6),
        last_day: date(2026, 12, 5),
    };
    assert_eq!(
        source.search(&search).expect("a listing"),
        StoreListing::default()
    );
    let cut = StoreListing {
        events: vec![store_event(1)],
        complete: false,
    };
    source.returns(cut.clone());
    assert_eq!(source.search(&search).expect("a listing"), cut);
    source.fails(SourceError::Unreachable("down".to_owned()));
    assert!(source.search(&search).is_err());
    assert_eq!(source.searched(), [search; 3]);
}

#[test]
fn unit_the_fake_pages_and_geocoder_record_and_answer() {
    let pages = FakeStoreEventDetails::default();
    pages.set(101, Ok(store_event_details(101)));
    let page: StoreEventDetails = pages.details(101).expect("a page");
    assert_eq!(page.applicants, 5);
    let missing = pages.details(7).expect_err("no page");
    assert_eq!(missing.to_string(), "TCG+ event 7: HTTP 404");
    assert_eq!(pages.read_ids(), [101, 7]);
    let geocoder = FakeGeocoder::default();
    geocoder.place("Vigo", (42.0, -8.0), "ES");
    let vigo = geocoder
        .locate("Vigo")
        .expect("an answer")
        .expect("a place");
    assert_eq!(vigo.country, "ES");
    assert_eq!(geocoder.locate("Atlantis"), Ok(None));
    geocoder.fail_with(GeocodeError("down".to_owned()));
    assert!(geocoder.locate("Vigo").is_err());
    assert_eq!(geocoder.asked(), ["Vigo", "Atlantis", "Vigo"]);
}
