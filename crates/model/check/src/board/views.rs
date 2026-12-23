/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:06.323854
+ Revised: 	2026/12/19 22:51:06.323854
*/

//! What the board gives the window: a tournament with what it shows beside it, a store event near home.

use crate::recency::Recency;
use bounty_board_core::dates::DateRange;
use bounty_board_core::events::{Regional, city_of};
use bounty_board_core::geo::Coordinates;
use bounty_board_core::money::TicketPrice;
use bounty_board_core::tracking::TrackedPage;
use bounty_board_events::{PrizeGallery, PrizeTable};
use bounty_board_stores::StoreEvent;
use jiff::Timestamp;
use jiff::civil::Date;
use std::collections::{BTreeMap, BTreeSet};

/// What the board reads beside the tournaments, to enrich each.
pub(super) struct Enrichment {
    pub located: BTreeMap<String, Option<Coordinates>>,
    pub countries: BTreeMap<String, Option<String>>,
    pub going: BTreeMap<i64, BTreeSet<i64>>,
    pub prices: BTreeMap<i64, TicketPrice>,
    pub prizes: BTreeMap<String, PrizeTable>,
    pub pictures: BTreeMap<String, PrizeGallery>,
    pub pages: BTreeMap<String, TrackedPage>,
}

/// A tournament as the window shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionalView {
    pub id: i64,
    pub regional: Regional,
    pub span: Option<DateRange>,
    pub first_seen: Timestamp,
    pub removed_at: Option<Timestamp>,
    /// The latest change of the tournament or of its page.
    pub last_changed_at: Option<Timestamp>,
    pub registration_opens_at: Option<Timestamp>,
    pub coordinates: Option<Coordinates>,
    pub distance_km: Option<f64>,
    pub price: Option<TicketPrice>,
    pub prizes: PrizeTable,
    pub prize_pictures: PrizeGallery,
    /// Regional, Treasure Cup, Extra Grand Battle... (from the page title).
    pub tournament: String,
    /// ISO code of the venue's country (from geocoding, else the address); empty when unknown.
    pub country: String,
    /// IDs of the players going.
    pub going: BTreeSet<i64>,
}

impl RegionalView {
    pub fn city(&self) -> String {
        city_of(&self.regional.venue)
    }

    pub fn days_until(&self, today: Date) -> Option<i64> {
        self.span
            .map(|span| i64::from((span.start - today).get_days()))
    }

    /// From its first day to its last, both included.
    pub fn is_ongoing(&self, today: Date) -> bool {
        self.span
            .is_some_and(|span| span.start <= today && today <= span.end)
    }

    pub fn is_past(&self, today: Date) -> bool {
        self.span.is_some_and(|span| span.end < today)
    }
}

impl Recency for RegionalView {
    fn first_seen(&self) -> Timestamp {
        self.first_seen
    }

    fn last_changed_at(&self) -> Option<Timestamp> {
        self.last_changed_at
    }
}

/// A store event as the Stores tab shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreEventView {
    pub event: StoreEvent,
    pub distance_km: Option<f64>,
    pub favourite: bool,
    pub first_seen: Timestamp,
    pub removed_at: Option<Timestamp>,
    pub last_changed_at: Option<Timestamp>,
}

impl StoreEventView {
    pub fn days_until(&self, today: Date) -> i64 {
        i64::from((self.event.starts_at.date() - today).get_days())
    }

    pub fn is_past(&self, now: Timestamp) -> bool {
        self.event.starts_at.timestamp() < now
    }
}

impl Recency for StoreEventView {
    fn first_seen(&self) -> Timestamp {
        self.first_seen
    }

    fn last_changed_at(&self) -> Option<Timestamp> {
        self.last_changed_at
    }
}
