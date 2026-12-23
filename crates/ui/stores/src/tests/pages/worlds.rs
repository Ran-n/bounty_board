/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:53:28.145585
+ Revised: 	2026/12/21 03:12:53.093144
*/

//! The made-up worlds the page is served on.

use super::super::made_up::{RAN, Stored, World, dragon, far, hobby, over};
use bounty_board_core::testing::start;
use bounty_board_stores::{
    EventStatus, StoreEvent, StoreEventDetails,
    testing::{in_madrid, store_event, store_event_details},
};
use jiff::civil::date;

/// Every made-up store event, ran signed in and entered in Dragon Cards' event.
pub(super) fn listed() -> World {
    let world = World::signed_in(&[RAN]).at_home();
    let old = Stored::new(StoreEvent {
        id: 4,
        store_id: 50,
        store_name: "Old Cards".to_owned(),
        starts_at: in_madrid(date(2026, 10, 2).at(18, 0, 0, 0)),
        ..store_event(4)
    });
    let mut party = hobby();
    party.event.series = "Pirates Party 2026 Vol.3".to_owned();
    world.found(vec![dragon(), party, over(), old]);
    world.data.finds_when_searched(vec![far()]);
    world.cards.enter(RAN, &[1]);
    let dragon_page = StoreEventDetails {
        applicants: 12,
        capacity: Some(16),
        ..store_event_details(1)
    };
    let full = StoreEventDetails {
        applicants: 16,
        capacity: Some(16),
        full: true,
        status: EventStatus::Closed,
        ..store_event_details(2)
    };
    world.cards.pages.known.set(1, Ok(dragon_page));
    world.cards.pages.known.set(2, Ok(full));
    world
}

/// Dragon Cards' event alone, long known, its store with neither a website nor a position.
pub(super) fn quiet() -> World {
    let world = World::new().at_home();
    let quiet = StoreEvent {
        coordinates: None,
        store_link: String::new(),
        ..store_event(1)
    };
    world.found(vec![Stored::new(quiet).long_known()]);
    world
}

/// Dragon Cards' event, its store a favourite; Hobby Port's, cancelled; Meeple's, gone from TCG+. Each long known and
/// without a lottery, so the three fit on the least window, buttons and all.
pub(super) fn crossed() -> World {
    let world = World::new().at_home();
    let mut cancelled = hobby().long_known();
    cancelled.event.cancelled = true;
    cancelled.event.lottery = false;
    let gone = Stored {
        removed_at: Some(start()),
        ..Stored::new(StoreEvent {
            store_id: 31,
            store_name: "Meeple".to_owned(),
            ..store_event(3)
        })
        .long_known()
    };
    world.found(vec![
        Stored::new(store_event(1)).long_known(),
        cancelled,
        gone,
    ]);
    world.settings(|settings| settings.stores.favourite_stores = vec![7]);
    world
}

/// Ran signed in and picked in the registered filter, entered in none of the events near home.
pub(super) fn none_registered() -> World {
    let world = World::signed_in(&[RAN]).at_home();
    world.found(vec![dragon(), hobby()]);
    world.settings(|settings| settings.view.stores.registered = RAN.to_string());
    world
}
