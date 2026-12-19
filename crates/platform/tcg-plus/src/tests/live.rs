/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.175769
+ Revised: 	2026/12/15 15:07:07.175769
*/

//! `tests/adapters/tcg_plus/test_live_details.py`: the contract test against the real Bandai TCG+, the event pages
//! of a few real store events read in full, without an account. Ignored by default (it needs the network and is
//! run only at the 1.0 release gate, through Tor or a proxy the user starts):
//! `cargo test -p bounty-board-tcg-plus -- --ignored`.

use crate::{TcgPlusEventDetails, TcgPlusEvents};
use bounty_board_core::clock::{local_date, utc_now};
use bounty_board_core::geo::Coordinates;
use bounty_board_http::{Client, Route};
use bounty_board_stores::{EventStatus, StoreEventDetailSource, StoreEventSource, StoreSearch};
use jiff::ToSpan;
use std::sync::Arc;

/// A city with plenty of store events at any time.
const MADRID: Coordinates = Coordinates {
    latitude: 40.4168,
    longitude: -3.7038,
};

#[test]
#[ignore = "live: reads the real TCG+; run at the release gate only"]
fn test_real_event_pages_read_in_full() {
    let client = Arc::new(Client::new(&Route::Environment).expect("a client"));
    let today = local_date(utc_now());
    let search = StoreSearch {
        centre: MADRID,
        radius_km: 50,
        first_day: today,
        last_day: today.checked_add(30.days()).expect("a day"),
    };
    let found = TcgPlusEvents::new(client.clone())
        .search(&search)
        .expect("a listing")
        .events;
    assert!(
        !found.is_empty(),
        "no store events around Madrid in the next 30 days"
    );
    let pages = TcgPlusEventDetails::new(client);
    for event in found.iter().take(5) {
        let d = pages.details(event.id).expect("a page");
        assert_eq!(d.event_id, event.id);
        assert_ne!(d.status, EventStatus::Unknown);
        assert!(d.applicants >= 0);
        assert!(
            !d.formats.is_empty(),
            "event {} has no named format",
            event.id
        );
        assert!(!d.description.is_empty());
    }
}
