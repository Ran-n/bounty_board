/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.366461
+ Revised: 	2026/12/15 16:19:28.431926
*/

//! `tests/domain/test_store_event_details.py`: a store event's TCG+ page, its places left, and the open details
//! saved with the Stores tab's view.

use crate::details::{EventStatus, StoreEventDetails};
use crate::testing::store_event_details;
use bounty_board_settings::format::{from_value, to_value};
use proptest::prelude::*;
use serde_json::json;

/// What a page says about its places.
struct Places {
    applicants: i64,
    capacity: Option<i64>,
    full: bool,
    lottery: bool,
}

/// A page with those places.
fn details(places: Places) -> StoreEventDetails {
    StoreEventDetails {
        applicants: places.applicants,
        capacity: places.capacity,
        full: places.full,
        lottery: places.lottery,
        ..store_event_details(101)
    }
}

#[test]
fn test_places_left() {
    let cases = [
        (5, Some(16), false, false, Some(11)),
        (16, Some(16), false, false, Some(0)),
        (20, Some(16), false, false, Some(0)),
        (3, Some(16), true, false, Some(0)),
        (3, None, false, false, None),
        (3, Some(16), false, true, None),
    ];
    for (applicants, capacity, full, lottery, left) in cases {
        let page = details(Places {
            applicants,
            capacity,
            full,
            lottery,
        });
        assert_eq!(
            page.places_left(),
            left,
            "{applicants} {capacity:?} {full} {lottery}"
        );
    }
}

#[test]
fn regression_counts_at_an_i64s_ends_leave_places_without_overflowing() {
    // a count past an i64 is read as i64::MIN or i64::MAX: the difference overflowed
    let left = |applicants, capacity: i64| {
        let places = Places {
            applicants,
            capacity: Some(capacity),
            full: false,
            lottery: false,
        };
        details(places).places_left()
    };
    assert_eq!(left(i64::MIN, i64::MAX), Some(i64::MAX));
    assert_eq!(left(i64::MAX, i64::MIN), Some(0));
    assert_eq!(left(-5, i64::MAX), Some(i64::MAX));
}

proptest! {
    #[test]
    fn property_places_left_is_never_negative_nor_more_than_capacity(
        applicants in 0_i64..=500, capacity in 1_i64..=500, full: bool,
    ) {
        let places = Places { applicants, capacity: Some(capacity), full, lottery: false };
        let left = details(places).places_left();
        let left = left.expect("a capacity shown, no lottery");
        prop_assert!((0..=capacity).contains(&left));
        prop_assert!(left == 0 || !full);
    }
}

#[test]
fn test_open_details_round_trip_and_default_to_none() {
    let saved = json!({"view": {"stores": {"open_details": [101, 102], "more_details": [102]}}});
    let data = to_value(&from_value(saved).expect("settings"));
    assert_eq!(data["view"]["stores"]["open_details"], json!([101, 102]));
    assert_eq!(data["view"]["stores"]["more_details"], json!([102]));
    let empty = to_value(&from_value(json!({})).expect("settings"));
    let stores = &empty["view"]["stores"];
    assert_eq!(stores["open_details"], json!([]));
    assert_eq!(stores["more_details"], json!([]));
}

#[test]
fn unit_every_status_has_the_python_value() {
    let values: Vec<&str> = EventStatus::ALL.iter().map(|s| s.as_str()).collect();
    assert_eq!(
        values,
        [
            "accepting",
            "closed",
            "drawn",
            "running",
            "finished",
            "unknown"
        ]
    );
}
