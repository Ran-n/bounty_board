/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:44:01.657449
+ Revised: 	2026/12/21 01:44:01.657449
*/

//! What the chips and the focus leave on the Map tab, from what it read last.

use crate::store_places::StorePlace;
use crate::venues::{Ident, count};
use bounty_board_check::{RegionalView, StoreEventView};
use bounty_board_i18n::{t_with, tn};
use jiff::{Timestamp, civil::Date};

/// What the chips and the focus leave on the map, as read last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    /// The tournaments shown, grouped by place; those without coordinates are left out.
    pub places: Vec<Vec<RegionalView>>,
    /// The stores shown.
    pub stores: Vec<StorePlace>,
    /// How many tournaments the chips (and the focus) let through, located or not.
    pub upcoming: usize,
    /// Whether the store events chip is on.
    pub stores_on: bool,
}

impl Shown {
    /// The tournaments with a place on the map.
    pub fn located(&self) -> usize {
        self.places.iter().map(Vec::len).sum()
    }

    /// The tournaments without one yet.
    pub fn missing(&self) -> usize {
        self.upcoming - self.located()
    }

    /// The store events on the map.
    pub fn store_events(&self) -> usize {
        self.stores.iter().map(Vec::len).sum()
    }

    /// Whether `ident` is on the map.
    pub fn has(&self, ident: Ident) -> bool {
        match ident {
            Ident::Event(id) => self.places.iter().any(|place| place[0].id == id),
            Ident::Store(id) => self
                .stores
                .iter()
                .any(|place| place[0].event.store_id == id),
        }
    }

    /// The place of the tournament `id`, when it is on the map.
    pub fn place_of(&self, id: i64) -> Option<&Vec<RegionalView>> {
        self.places
            .iter()
            .find(|place| place.iter().any(|view| view.id == id))
    }

    /// The store `id`, when it is on the map.
    pub fn store(&self, id: i64) -> Option<&StorePlace> {
        self.stores
            .iter()
            .find(|place| place[0].event.store_id == id)
    }

    /// The line over the map: how many tournaments are on it and how many aren't yet, and the store events.
    pub fn status(&self) -> String {
        let mut parts = vec![tn("map.located", count(self.located()), &[])];
        if self.missing() > 0 {
            parts.push(tn("map.missing", count(self.missing()), &[]));
        }
        if self.stores_on {
            let events = tn("count.store_events", count(self.store_events()), &[]);
            let stores = tn("count.stores", count(self.stores.len()), &[]);
            parts.push(t_with(
                "map.store_summary",
                &[("events", &events), ("stores", &stores)],
            ));
        }
        parts.join(" · ")
    }
}

/// What the tab read.
#[derive(Clone, Copy, Debug)]
pub struct Read<'a> {
    pub views: &'a [RegionalView],
    /// `None` while no read of them was needed (the chip off, no store in focus).
    pub store_views: Option<&'a [StoreEventView]>,
    pub today: Date,
    pub now: Timestamp,
}
