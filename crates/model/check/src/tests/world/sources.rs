/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:10.097126
+ Revised: 	2026/12/19 23:21:46.861046
*/

//! The sources as a test sets them up (Python's `FakeSource`, `FakeStoreSource`, `FakeProductSource`), each with
//! a hook that runs before it answers: to hold calls together (a barrier), to fail the database, or to panic as a
//! bug in the source would (Python's tests set an exception as the answer).

use super::uow::locked;
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_core::failures::SourceError;
use bounty_board_events::testing::{FakeEventSource, SiteAnswers};
use bounty_board_events::{EventSource, PrizeTable, RegionalsPage};
use bounty_board_products::testing::FakeProductSource;
use bounty_board_products::{Product, ProductDetails, ProductSource};
use bounty_board_stores::testing::FakeStoreSource;
use bounty_board_stores::{StoreEvent, StoreEventSource, StoreListing, StoreSearch};
use std::sync::{Arc, Mutex};

/// Runs before a call, given what it was asked (a page's URL; "" when nothing).
pub type Hook = Arc<dyn Fn(&str) + Send + Sync>;

/// A hook a test may set.
#[derive(Default)]
pub struct Slot(Mutex<Option<Hook>>);

impl Slot {
    pub fn set(&self, hook: impl Fn(&str) + Send + Sync + 'static) {
        *locked(&self.0) = Some(Arc::new(hook));
    }

    pub fn run(&self, asked: &str) {
        let hook = locked(&self.0).clone();
        if let Some(hook) = hook {
            hook(asked);
        }
    }
}

/// The official site.
#[derive(Default)]
pub struct Site {
    pub inner: FakeEventSource,
    pub on_pages: Slot,
    pub on_tournament_pages: Slot,
    pub on_regionals: Slot,
    pub on_locations: Slot,
    /// Tournament pages to read that the event list doesn't name.
    unlisted: Mutex<Vec<String>>,
}

impl Site {
    pub fn set(&self, change: impl FnOnce(&mut SiteAnswers)) {
        self.inner.set(change);
    }

    /// The check reads the tournament page `url` too, which the event list doesn't name.
    pub fn reads_also(&self, url: &str) {
        locked(&self.unlisted).push(url.to_owned());
    }

    /// The event list lists `pages`.
    pub fn pages(&self, pages: &[EventPage]) {
        self.set(|a| a.pages = Some(Ok(pages.to_vec())));
    }

    /// The event list fails with `error`.
    pub fn pages_fail(&self, error: SourceError) {
        self.set(|a| a.pages = Some(Err(error)));
    }

    /// The pages the event list gives now.
    pub fn listed(&self) -> Vec<EventPage> {
        self.inner.fetch_event_pages().unwrap_or_default()
    }

    /// Page `url` lists `regionals` (and the default prizes unless set).
    pub fn regionals(&self, url: &str, regionals: &[Regional]) {
        self.set(|a| {
            a.regionals.insert(url.to_owned(), Ok(regionals.to_vec()));
        });
    }

    /// Page `url` can't be read.
    pub fn regionals_fail(&self, url: &str, error: SourceError) {
        self.set(|a| {
            a.regionals.insert(url.to_owned(), Err(error));
        });
    }

    /// Adds `regional` to what page `url` lists.
    pub fn add_regional(&self, url: &str, regional: Regional) {
        self.set(|a| {
            let listed = a
                .regionals
                .entry(url.to_owned())
                .or_insert_with(|| Ok(Vec::new()));
            if let Ok(listed) = listed {
                listed.push(regional);
            }
        });
    }

    pub fn prizes(&self, url: &str, table: PrizeTable) {
        self.set(|a| {
            a.prizes.insert(url.to_owned(), table);
        });
    }

    pub fn missed(&self, url: &str, missed: usize) {
        self.set(|a| {
            a.missed.insert(url.to_owned(), missed);
        });
    }

    pub fn locations(&self, url: &str, found: Result<Vec<String>, SourceError>) {
        self.set(|a| {
            a.locations.insert(url.to_owned(), found);
        });
    }

    pub fn located(&self) -> Vec<String> {
        self.inner.located()
    }
}

impl EventSource for Site {
    fn events_url(&self) -> &str {
        self.inner.events_url()
    }

    fn fetch_event_pages(&self) -> Result<Vec<EventPage>, SourceError> {
        self.on_pages.run("");
        self.inner.fetch_event_pages()
    }

    fn tournament_pages(&self, pages: &[EventPage]) -> Vec<String> {
        self.on_tournament_pages.run("");
        let unlisted = locked(&self.unlisted).clone();
        [self.inner.tournament_pages(pages), unlisted].concat()
    }

    fn fetch_regionals(&self, page_url: &str) -> Result<RegionalsPage, SourceError> {
        self.on_regionals.run(page_url);
        self.inner.fetch_regionals(page_url)
    }

    fn fetch_locations(&self, page_url: &str) -> Result<Vec<String>, SourceError> {
        self.on_locations.run(page_url);
        self.inner.fetch_locations(page_url)
    }
}

/// TCG+'s search.
#[derive(Default)]
pub struct StoreFeed {
    pub inner: FakeStoreSource,
    pub on_search: Slot,
}

impl StoreFeed {
    /// The next searches list `events`, complete.
    pub fn returns(&self, events: &[StoreEvent]) {
        self.inner.returns(StoreListing {
            events: events.to_vec(),
            complete: true,
        });
    }

    /// The next searches list `events` and are cut short.
    pub fn returns_cut_short(&self, events: &[StoreEvent]) {
        self.inner.returns(StoreListing {
            events: events.to_vec(),
            complete: false,
        });
    }

    pub fn fails(&self, error: SourceError) {
        self.inner.fails(error);
    }

    pub fn searched(&self) -> Vec<StoreSearch> {
        self.inner.searched()
    }
}

impl StoreEventSource for StoreFeed {
    fn search(&self, search: &StoreSearch) -> Result<StoreListing, SourceError> {
        self.on_search.run("");
        self.inner.search(search)
    }
}

/// The product list.
#[derive(Default)]
pub struct ProductFeed {
    pub inner: FakeProductSource,
    pub on_read: Slot,
}

impl ProductFeed {
    pub fn returns(&self, products: &[Product]) {
        self.inner.returns(Ok(products.to_vec()));
    }

    pub fn fails(&self, error: SourceError) {
        self.inner.returns(Err(error));
    }

    pub fn details(&self, link: &str, details: Result<ProductDetails, SourceError>) {
        locked(&self.inner.details).insert(link.to_owned(), details);
    }

    pub fn reads(&self) -> usize {
        self.inner.reads()
    }
}

impl ProductSource for ProductFeed {
    fn fetch_products(&self) -> Result<Vec<Product>, SourceError> {
        self.on_read.run("");
        self.inner.fetch_products()
    }

    fn fetch_details(&self, link: &str) -> Result<ProductDetails, SourceError> {
        self.inner.fetch_details(link)
    }
}
