/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:31.866948
+ Revised: 	2026/12/21 02:15:31.866948
*/

//! The worlds the tests start from, as Python's fixtures of `tests/ui/test_stores.py` built them.

use super::{Stored, World};
use bounty_board_core::{events::FieldChange, money::Money, testing::start};
use bounty_board_stores::{
    StoreEvent,
    testing::{FAR, TOWN, in_madrid, store_event},
};
use jiff::{SignedDuration, civil::date};

/// Dragon Cards' tournament on the 10th, its fee raised from €5 to €6 and its registration opening tomorrow.
pub fn dragon() -> Stored {
    let event = StoreEvent {
        registration_opens_at: Some(start() + SignedDuration::from_hours(24)),
        entry_fee: Some(Money::new(600, "EUR")),
        ..store_event(1)
    };
    let change = FieldChange {
        field: "entry_fee".to_owned(),
        old: "€5".to_owned(),
        new: "€6".to_owned(),
    };
    Stored {
        changes: vec![(start(), change)],
        ..Stored::new(event)
    }
}

/// Hobby Port's free lottery the same day, 22 km away.
pub fn hobby() -> Stored {
    Stored::new(StoreEvent {
        store_id: 30,
        store_name: "Hobby Port".to_owned(),
        coordinates: Some(TOWN),
        entry_fee: Some(Money::new(0, "EUR")),
        lottery: true,
        ..store_event(2)
    })
}

/// Dragon Cards' tournament of the day before, over.
pub fn over() -> Stored {
    Stored::new(StoreEvent {
        starts_at: in_madrid(date(2026, 10, 3).at(17, 0, 0, 0)),
        ..store_event(3)
    })
}

/// Coruña Duel Hall's tournament, 127 km away.
pub fn far() -> Stored {
    Stored::new(StoreEvent {
        store_id: 40,
        store_name: "Coruña Duel Hall".to_owned(),
        coordinates: Some(FAR),
        ..store_event(5)
    })
}

/// Python's `stocked`: Dragon Cards and Hobby Port upcoming, Dragon Cards' event of the day before over.
pub fn stocked() -> World {
    let world = World::new().at_home();
    world.found(vec![dragon(), hobby(), over()]);
    world
}

/// Python's `mixed`: a store tournament, a Pirates Party and a pre-release near home.
pub fn mixed() -> World {
    let world = World::new().at_home();
    let mut party = hobby();
    party.event.series = "Pirates Party 2026 Vol.3".to_owned();
    let mut pre = Stored::new(StoreEvent {
        store_id: 31,
        store_name: "Meeple".to_owned(),
        series: "OP-14 Pre-Release Event".to_owned(),
        ..store_event(3)
    });
    pre.first_seen = start();
    world.found(vec![Stored::new(store_event(1)), party, pre]);
    world
}

/// Python's `around`: events 1.3, 22 and 127 km from home, all stored by a search that reached 150 km.
pub fn around() -> World {
    let world = World::new().at_home();
    let stored = vec![Stored::new(store_event(1)), hobby(), far()];
    world.cards.list(
        stored.iter().map(|stored| stored.event.clone()).collect(),
        &world.clock,
    );
    world.data.found(150, stored);
    world
}
