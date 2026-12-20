/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.308902
+ Revised: 	2026/12/20 11:52:10.128218
*/

//! The made-up web: the official site, TCG+'s lists, the geocoder, the map's tiles and the releases.

use super::{
    Twist, VERSION, data,
    outside::{Noted, Outside},
    pictures::DrawnTiles,
};
use crate::composition::Sources;
use bounty_board_core::{events::EventPage, failures::SourceError, geo::Place};
use bounty_board_events::{EventSource, RegionalsPage, testing::FakeEventSource};
use bounty_board_map::{Tile, TileError, TileKey, TileSource};
use bounty_board_products::{
    Product, ProductDetails, ProductSource, TicketPage, TicketPageError, TicketPages,
    testing::{FakeProductSource, FakeTicketPages},
};
use bounty_board_stores::{
    GeocodeError, Geocoder, StoreEventDetailSource, StoreEventDetails, StoreEventSource,
    StoreListing, StoreSearch,
    testing::{FakeGeocoder, FakeStoreEventDetails, FakeStoreSource},
};
use bounty_board_update::{
    Release, ReleaseFeed,
    testing::{FakeReleaseFeed, release},
};
use serde_json::json;
use std::sync::Arc;

/// The version out in a world with [`Twist::NewVersion`].
pub const NEW_VERSION: &str = "99.0.0";

pub struct Web {
    site: Arc<Noted<FakeEventSource>>,
    products: Arc<Noted<FakeProductSource>>,
    store_events: Arc<Noted<FakeStoreSource>>,
    store_details: Arc<Noted<FakeStoreEventDetails>>,
    tickets: Arc<Noted<FakeTicketPages>>,
    geocoder: Arc<Noted<FakeGeocoder>>,
    tiles: Arc<Noted<DrawnTiles>>,
    releases: Arc<Noted<FakeReleaseFeed>>,
}

impl Web {
    pub fn new(outside: &Arc<Outside>, twists: &[Twist]) -> Self {
        let version = if twists.contains(&Twist::NewVersion) {
            NEW_VERSION
        } else {
            VERSION
        };
        let feed = FakeReleaseFeed::answering(release(version));
        Self {
            site: Arc::new(Noted::new(outside, "site", data::site())),
            products: Arc::new(Noted::new(outside, "product list", data::products())),
            store_events: Arc::new(Noted::new(outside, "store events", data::store_events())),
            store_details: Arc::new(Noted::new(outside, "store event page", data::details())),
            tickets: Arc::new(Noted::new(outside, "ticket page", data::tickets())),
            geocoder: Arc::new(Noted::new(outside, "geocoder", data::places())),
            tiles: Arc::new(Noted::new(outside, "map tiles", DrawnTiles)),
            releases: Arc::new(Noted::new(outside, "releases", feed)),
        }
    }

    pub fn sources(&self) -> Sources {
        Sources {
            site: self.site.clone(),
            products: self.products.clone(),
            ticket_pages: self.tickets.clone(),
            store_events: self.store_events.clone(),
            store_details: self.store_details.clone(),
            geocoder: self.geocoder.clone(),
            tiles: self.tiles.clone(),
            releases: self.releases.clone(),
        }
    }

    /// From now on the lists say what the second check finds: something new, and something changed.
    pub fn more_is_listed(&self) {
        data::list_more(
            &self.site.inner,
            &self.store_events.inner,
            &self.products.inner,
        );
    }
}

impl EventSource for Noted<FakeEventSource> {
    fn events_url(&self) -> &str {
        self.inner.events_url()
    }

    fn fetch_event_pages(&self) -> Result<Vec<EventPage>, SourceError> {
        self.note("the events list").fetch_event_pages()
    }

    fn tournament_pages(&self, pages: &[EventPage]) -> Vec<String> {
        self.inner.tournament_pages(pages)
    }

    fn fetch_regionals(&self, page_url: &str) -> Result<RegionalsPage, SourceError> {
        self.note(page_url).fetch_regionals(page_url)
    }

    fn fetch_locations(&self, page_url: &str) -> Result<Vec<String>, SourceError> {
        self.note(page_url).fetch_locations(page_url)
    }
}

impl ProductSource for Noted<FakeProductSource> {
    fn fetch_products(&self) -> Result<Vec<Product>, SourceError> {
        self.note("the product list").fetch_products()
    }

    fn fetch_details(&self, link: &str) -> Result<ProductDetails, SourceError> {
        self.note(link).fetch_details(link)
    }
}

impl TicketPages for Noted<FakeTicketPages> {
    fn read(&self, url: &str) -> Result<TicketPage, TicketPageError> {
        self.note(url).read(url)
    }
}

impl StoreEventSource for Noted<FakeStoreSource> {
    fn search(&self, search: &StoreSearch) -> Result<StoreListing, SourceError> {
        let (from, until) = (search.first_day.to_string(), search.last_day.to_string());
        self.note(json!({"radius_km": search.radius_km, "from": from, "until": until}))
            .search(search)
    }
}

impl StoreEventDetailSource for Noted<FakeStoreEventDetails> {
    fn details(&self, event_id: i64) -> Result<StoreEventDetails, SourceError> {
        self.note(event_id).details(event_id)
    }
}

impl Geocoder for Noted<FakeGeocoder> {
    fn locate(&self, query: &str) -> Result<Option<Place>, GeocodeError> {
        self.note(query).locate(query)
    }
}

impl TileSource for Noted<DrawnTiles> {
    fn tile(&self, key: TileKey) -> Result<Tile, TileError> {
        self.note(key.to_string()).tile(key)
    }
}

impl ReleaseFeed for Noted<FakeReleaseFeed> {
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn latest(&self) -> Result<Release, SourceError> {
        self.note("the latest release").latest()
    }
}
