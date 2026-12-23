/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:53.283571
+ Revised: 	2026/12/21 15:42:45.117799
*/

//! `tests/application/test_ticket_prices.py`, on the stores in memory: what Python's `seed` stored by running a
//! check (the fake site's tournaments) is stored directly, and the prices are read from the price store.

use super::barrier::Barrier;
use crate::ports::{TicketPage, TicketPageError, TicketPages};
use crate::testing::{FakeTicketPages, ProductsState};
use crate::ticket_prices::TicketPrices;
use bounty_board_core::clock::Clock;
use bounty_board_core::events::Regional;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::money::{Money, TicketPrice};
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::StoreError;
use bounty_board_core::testing::{FakeClock, REG_URL, page, regional};
use bounty_board_events::ports::EventStore;
use bounty_board_events::testing::{FakeEventSource, MemoryUow, store_site};
use std::collections::BTreeMap;
use std::sync::Arc;

struct World {
    uow: MemoryUow<ProductsState>,
    source: FakeEventSource,
    pages: Arc<FakeTicketPages>,
    clock: FakeClock,
}

impl World {
    fn new() -> Self {
        Self {
            uow: MemoryUow::new(ProductsState::default()),
            source: FakeEventSource::default(),
            pages: Arc::new(FakeTicketPages::default()),
            clock: FakeClock::default(),
        }
    }

    /// The tournaments a check of the fake site would have stored.
    fn seed(&self, regionals: &[Regional]) {
        self.source.set(|site| {
            site.pages = Some(Ok(vec![page(REG_URL)]));
            site.regionals
                .insert(REG_URL.to_owned(), Ok(regionals.to_vec()));
        });
        self.check();
    }

    /// A check of the fake site, as it lists tournaments now (Python's `wired.check.run()`).
    fn check(&self) {
        let stored = store_site(&self.uow, &self.source, self.clock.now());
        assert_eq!(stored, Ok(()));
    }

    fn prices_with(&self, pages: Arc<dyn TicketPages>) -> TicketPrices<MemoryUow<ProductsState>> {
        TicketPrices::new(self.uow.clone(), pages, Arc::new(self.clock.clone()))
    }

    fn prices(&self) -> TicketPrices<MemoryUow<ProductsState>> {
        self.prices_with(self.pages.clone())
    }

    /// Each tournament's price by its link (Python's `prices(wired)`).
    fn known(&self) -> BTreeMap<String, Option<TicketPrice>> {
        let mut state = self.uow.state();
        let tracked = state.events.events.regionals().unwrap_or_default();
        tracked
            .into_iter()
            .map(|t| (t.regional.link, state.prices.prices.get(&t.id).cloned()))
            .collect()
    }

    fn money(&self, link: &str) -> Option<Money> {
        self.known()[link]
            .as_ref()
            .and_then(|price| price.money.clone())
    }
}

fn linked(organizer: &str, link: &str) -> Regional {
    Regional {
        organizer: organizer.to_owned(),
        link: link.to_owned(),
        ..regional()
    }
}

#[test]
fn test_refresh_reads_each_upcoming_ticket_page() {
    let world = World::new();
    world.seed(&[
        linked("Victory Road", "https://t.test/a"),
        linked("B", "https://t.test/b"),
    ]);
    world
        .pages
        .set("https://t.test/a", "Regional Player Ticket €38.00");
    world.pages.set("https://t.test/b", "Sold out");
    assert_eq!(world.prices().refresh(&StopSignal::new()), Ok(2));
    assert_eq!(
        world.money("https://t.test/a"),
        Some(Money::new(3800, "EUR"))
    );
    let sold_out = world.known()["https://t.test/b"].clone();
    assert!(sold_out.is_some_and(|p| p.money.is_none() && p.checked_at == world.clock.now()));
}

#[test]
fn test_refresh_uses_the_currency_the_page_declares() {
    let world = World::new();
    world.seed(&[linked("Victory Road", "https://t.test/br")]);
    world
        .pages
        .set("https://t.test/br", "Regional Inscrição: 75,00");
    world.pages.declare_currency("BRL");
    assert!(world.prices().refresh(&StopSignal::new()).is_ok());
    assert_eq!(
        world.money("https://t.test/br"),
        Some(Money::new(7500, "BRL"))
    );
}

#[test]
fn test_refresh_skips_past_and_removed() {
    let world = World::new();
    let past = Regional {
        date_text: "September 1, 2026".to_owned(),
        ..linked("Past", "https://t.test/past")
    };
    world.seed(&[past, linked("Gone", "https://t.test/gone")]);
    world.source.set(|site| {
        if let Some(Ok(listed)) = site.regionals.get_mut(REG_URL) {
            listed.retain(|regional| regional.organizer != "Gone");
        }
    });
    world.check();
    let gone = world
        .uow
        .state()
        .events
        .events
        .regionals()
        .unwrap_or_default();
    assert!(
        gone.iter()
            .any(|t| t.regional.organizer == "Gone" && t.removed_at.is_some())
    );
    assert_eq!(world.prices().refresh(&StopSignal::new()), Ok(0));
    assert!(world.pages.reads().is_empty());
}

#[test]
fn test_unreachable_page_is_retried_next_time_without_storing_anything() {
    let world = World::new();
    world.seed(&[linked("Victory Road", "https://t.test/down")]);
    assert_eq!(world.prices().refresh(&StopSignal::new()), Ok(0));
    assert_eq!(world.known()["https://t.test/down"], None);
    world.pages.set("https://t.test/down", "Price €30");
    assert!(world.prices().refresh(&StopSignal::new()).is_ok());
    assert_eq!(
        world.money("https://t.test/down"),
        Some(Money::new(3000, "EUR"))
    );
}

#[test]
fn test_refresh_honours_stop() {
    let world = World::new();
    world.seed(&[linked("Victory Road", "https://t.test/a")]);
    let stop = StopSignal::new();
    stop.set();
    let (read, logged) = logs_at(tracing::Level::INFO, || world.prices().refresh(&stop));
    assert_eq!(read, Ok(0));
    assert!(world.pages.reads().is_empty());
    assert!(
        logged.contains("ticket price lookups interrupted after 0"),
        "{logged}"
    );
}

#[test]
fn test_refresh_updates_a_known_price() {
    let world = World::new();
    world.seed(&[linked("Victory Road", "https://t.test/a")]);
    world.pages.set("https://t.test/a", "Price €38");
    assert!(world.prices().refresh(&StopSignal::new()).is_ok());
    world.pages.set("https://t.test/a", "Price €42");
    assert!(world.prices().refresh(&StopSignal::new()).is_ok());
    assert_eq!(
        world.money("https://t.test/a"),
        Some(Money::new(4200, "EUR"))
    );
}

/// The fake pages, each read waiting at a barrier first (Python's monkeypatched `read`).
struct Waiting {
    pages: Arc<FakeTicketPages>,
    barrier: Barrier,
}

impl TicketPages for Waiting {
    fn read(&self, url: &str) -> Result<TicketPage, TicketPageError> {
        self.barrier.wait(); // one page after the other would break the barrier
        self.pages.read(url)
    }
}

#[test]
fn test_ticket_pages_are_read_side_by_side() {
    let world = World::new();
    world.seed(&[
        linked("Victory Road", "https://t.test/a"),
        linked("B", "https://t.test/b"),
    ]);
    world.pages.set("https://t.test/a", "Ticket €38");
    world.pages.set("https://t.test/b", "Ticket €40");
    let waiting = Waiting {
        pages: world.pages.clone(),
        barrier: Barrier::new(2),
    };
    let (read, logged) = logs_at(tracing::Level::INFO, || {
        world
            .prices_with(Arc::new(waiting))
            .refresh(&StopSignal::new())
    });
    assert_eq!(read, Ok(2));
    let labels: Vec<(String, String)> = world
        .known()
        .into_iter()
        .map(|(link, price)| {
            (
                link,
                price
                    .and_then(|p| p.money)
                    .map(|m| m.label())
                    .unwrap_or_default(),
            )
        })
        .collect();
    let expected = [("https://t.test/a", "€38"), ("https://t.test/b", "€40")]
        .map(|(link, label)| (link.to_owned(), label.to_owned()));
    assert_eq!(labels, expected);
    assert!(logged.contains("read 2 ticket page(s)"), "{logged}");
}

#[test]
fn unit_a_store_that_fails_is_reported() {
    let world = World::new();
    world.seed(&[linked("Victory Road", "https://t.test/a")]);
    world
        .uow
        .fail_with(Some(StoreError::Failed("locked".to_owned())));
    assert!(world.prices().refresh(&StopSignal::new()).is_err());
}

struct Buggy;

impl TicketPages for Buggy {
    fn read(&self, _url: &str) -> Result<TicketPage, TicketPageError> {
        panic!("a bug in the reader");
    }
}

#[test]
fn unit_a_bug_reading_a_page_is_raised_again() {
    let world = World::new();
    world.seed(&[linked("Victory Road", "https://t.test/a")]);
    let prices = world.prices_with(Arc::new(Buggy));
    let raised = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        prices.refresh(&StopSignal::new())
    }));
    let text = raised
        .err()
        .map(|panic| bounty_board_core::panics::panic_text(panic.as_ref()).to_owned());
    assert!(text.is_some_and(|text| text.contains("a bug in the reader")));
}

#[test]
fn unit_the_prices_say_what_they_read_the_pages_with() {
    let w = World::new();
    let pages: Arc<dyn TicketPages> = w.pages.clone();
    assert!(Arc::ptr_eq(w.prices().pages(), &pages));
}
