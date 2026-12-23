/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:43.275022
+ Revised: 	2026/12/15 15:19:43.275022
*/

//! In-memory fakes of this crate's ports (`tests/fakes.py`'s part for the products), for the tests of this crate
//! and the crates above it (feature `test-support`): the product list, ticket pages, the product and price stores,
//! and a state with them for `bounty_board_events::testing::MemoryUow`.

mod sources;
mod stores;

pub use sources::{FakeProductSource, FakeTicketPages, product};
pub use stores::{MemoryProductStore, MemoryTicketPriceStore};

use crate::ports::{Prices, ProductStore, Products, TicketPriceStore};
use bounty_board_events::testing::{
    EventsState, HasEvents, HasPrizes, MemoryEventStore, MemoryPrizeStore, MemoryWork,
};

/// A state that holds the products.
pub trait HasProducts {
    fn product_store(&mut self) -> &mut MemoryProductStore;
}

/// A state that holds the ticket prices.
pub trait HasPrices {
    fn price_store(&mut self) -> &mut MemoryTicketPriceStore;
}

impl<S: HasProducts> Products for MemoryWork<S> {
    fn products(&mut self) -> &mut dyn ProductStore {
        self.state.product_store()
    }
}

impl<S: HasPrices> Prices for MemoryWork<S> {
    fn prices(&mut self) -> &mut dyn TicketPriceStore {
        self.state.price_store()
    }
}

/// The events, prizes, products and ticket prices, what this crate's use cases need.
#[derive(Debug, Clone, Default)]
pub struct ProductsState {
    pub events: EventsState,
    pub products: MemoryProductStore,
    pub prices: MemoryTicketPriceStore,
}

impl HasEvents for ProductsState {
    fn event_store(&mut self) -> &mut MemoryEventStore {
        &mut self.events.events
    }
}

impl HasPrizes for ProductsState {
    fn prize_store(&mut self) -> &mut MemoryPrizeStore {
        &mut self.events.prizes
    }
}

impl HasProducts for ProductsState {
    fn product_store(&mut self) -> &mut MemoryProductStore {
        &mut self.products
    }
}

impl HasPrices for ProductsState {
    fn price_store(&mut self) -> &mut MemoryTicketPriceStore {
        &mut self.prices
    }
}
