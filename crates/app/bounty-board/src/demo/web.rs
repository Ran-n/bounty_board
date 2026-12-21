/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.308902
+ Revised: 	2026/12/21 10:54:37.175939
*/

//! The made-up web: the official site, TCG+'s lists, the geocoder, the map's tiles and the releases.

use super::{
    Twist, VERSION, data,
    outside::{Noted, Outside},
    pictures::DrawnTiles,
};
use crate::{composition::Sources, paths::DataFolder};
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
    testing::{FakeReleaseFeed, Files, release, release_with},
};
use serde_json::json;
use std::{path::PathBuf, sync::Arc};

/// The version out in a world with [`Twist::NewVersion`].
pub const NEW_VERSION: &str = "99.0.0";
/// Once this file is in the data folder, the next check finds [`data::NEW_ORGANIZER`]'s tournament.
pub const NEW_TOURNAMENT: &str = "new_tournament";
/// With [`Twist::VersionLater`], the new version is out once this file is in the data folder.
pub const OUT_LATER: &str = "version_out";

pub struct Web {
    site: Arc<Noted<FakeEventSource>>,
    products: Arc<Noted<FakeProductSource>>,
    store_events: Arc<Noted<FakeStoreSource>>,
    store_details: Arc<Noted<FakeStoreEventDetails>>,
    tickets: Arc<Noted<FakeTicketPages>>,
    geocoder: Arc<Noted<FakeGeocoder>>,
    tiles: Arc<Noted<DrawnTiles>>,
    releases: Arc<dyn ReleaseFeed>,
    /// With [`Twist::Empty`]: nothing is ever listed.
    empty: bool,
}

/// What the release feed answers: the current version until the test puts [`OUT_LATER`] in the data folder, and the new
/// one after.
struct Later {
    flag: PathBuf,
    before: FakeReleaseFeed,
    after: FakeReleaseFeed,
}

impl ReleaseFeed for Noted<Later> {
    fn name(&self) -> &'static str {
        self.inner.before.name()
    }

    fn latest(&self) -> Result<Release, SourceError> {
        let later = self.note("the latest release");
        if later.flag.exists() {
            later.after.latest()
        } else {
            later.before.latest()
        }
    }
}

/// The store events' pages; in a world with [`Twist::AutoEntry`], every listed event has one.
fn details(twists: &[Twist]) -> FakeStoreEventDetails {
    let pages = data::details();
    if twists.contains(&Twist::AutoEntry) {
        data::every_page(&pages);
    }
    pages
}

/// A site that lists no event page, so no tournament either.
fn nothing_on_the_site() -> FakeEventSource {
    let site = FakeEventSource::default();
    site.set(|answers| answers.pages = Some(Ok(Vec::new())));
    site
}

/// The release of the version out, as the twists make it.
fn out(twists: &[Twist]) -> Release {
    if !twists.contains(&Twist::NewVersion) {
        return release(VERSION);
    }
    let files = if twists.contains(&Twist::Unsigned) {
        Files::Unsigned
    } else {
        Files::Signed
    };
    release_with(NEW_VERSION, files)
}

impl Web {
    pub fn new(outside: &Arc<Outside>, folder: &DataFolder, twists: &[Twist]) -> Self {
        let feed = FakeReleaseFeed::answering(out(twists));
        let releases: Arc<dyn ReleaseFeed> = if twists.contains(&Twist::VersionLater) {
            let later = Later {
                flag: folder.root().join(OUT_LATER),
                before: FakeReleaseFeed::answering(release(VERSION)),
                after: feed,
            };
            Arc::new(Noted::new(outside, "releases", later))
        } else {
            Arc::new(Noted::new(outside, "releases", feed))
        };
        let empty = twists.contains(&Twist::Empty);
        let (site, products, store_events) = if empty {
            (
                nothing_on_the_site(),
                FakeProductSource::default(),
                FakeStoreSource::default(),
            )
        } else {
            (data::site(), data::products(), data::store_events())
        };
        Self {
            site: Arc::new(Noted::new(outside, "site", site)),
            products: Arc::new(Noted::new(outside, "product list", products)),
            store_events: Arc::new(Noted::new(outside, "store events", store_events)),
            store_details: Arc::new(Noted::new(outside, "store event page", details(twists))),
            tickets: Arc::new(Noted::new(outside, "ticket page", data::tickets())),
            geocoder: Arc::new(Noted::new(outside, "geocoder", data::places())),
            tiles: Arc::new(Noted::new(outside, "map tiles", DrawnTiles)),
            releases,
            empty,
        }
    }

    /// Whether nothing is ever listed ([`Twist::Empty`]).
    pub fn is_empty(&self) -> bool {
        self.empty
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
        if self.empty {
            return;
        }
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

    /// With [`NEW_TOURNAMENT`] in the data folder, the page lists one more tournament.
    fn fetch_regionals(&self, page_url: &str) -> Result<RegionalsPage, SourceError> {
        let mut page = self.note(page_url).fetch_regionals(page_url)?;
        if self.folder().join(NEW_TOURNAMENT).exists() {
            page.regionals.push(data::new_tournament());
        }
        Ok(page)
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
        let mut listing = self
            .note(json!({"radius_km": search.radius_km, "from": from, "until": until}))
            .search(search)?;
        if let Some(opens) = opening(self.folder()) {
            let later = listing
                .events
                .iter_mut()
                .filter(|event| event.id == OPENS_LATER);
            later.for_each(|event| event.registration_opens_at = Some(opens));
        }
        Ok(listing)
    }
}

impl StoreEventDetailSource for Noted<FakeStoreEventDetails> {
    fn details(&self, event_id: i64) -> Result<StoreEventDetails, SourceError> {
        let mut page = self.note(event_id).details(event_id)?;
        if let Some(opens) = opening(self.folder()).filter(|_| event_id == OPENS_LATER) {
            page.registration_opens_at = Some(opens);
        }
        Ok(page)
    }
}

/// The store event whose entries open during the run, in a world with [`Twist::AutoEntry`].
pub const OPENS_LATER: i64 = 101;
/// Where that world keeps when they open.
const OPENS_AT: &str = "entries_open_at";

/// When [`OPENS_LATER`]'s entries open, in a world with [`Twist::AutoEntry`] (`folder` holds it).
pub(crate) fn opening(folder: &std::path::Path) -> Option<jiff::Timestamp> {
    std::fs::read_to_string(folder.join(OPENS_AT))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// In a world with [`Twist::AutoEntry`], [`OPENS_LATER`]'s entries open at `opens`.
pub fn open_entries_at(folder: &DataFolder, opens: jiff::Timestamp) {
    if let Err(error) = std::fs::write(folder.root().join(OPENS_AT), opens.to_string()) {
        tracing::error!(target: "bounty_board::demo", "{OPENS_AT}: {error}");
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
