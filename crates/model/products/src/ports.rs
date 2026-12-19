/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:41.501018
+ Revised: 	2026/12/15 15:19:41.501018
*/

//! Ports: where the product list comes from (the official site's product page), where organizers' ticket pages
//! are read, and where products and ticket prices are kept.

use crate::products::{Product, ProductDetails, StoredProduct, TrackedProduct};
use bounty_board_core::diff::Diff;
use bounty_board_core::failures::SourceError;
use bounty_board_core::money::TicketPrice;
use bounty_board_core::store::StoreError;
use bounty_board_events::ports::DatedChange;
use jiff::Timestamp;
use std::collections::BTreeMap;

/// Port: the product list.
pub trait ProductSource: Send + Sync {
    /// Every product listed, newest first, as the site orders them (repeats possible). A `SourceError` when the
    /// list can't be read, `Layout` when it reads as empty.
    fn fetch_products(&self) -> Result<Vec<Product>, SourceError>;

    /// What the product's own page says beyond the list.
    fn fetch_details(&self, link: &str) -> Result<ProductDetails, SourceError>;
}

/// The ticket page could not be downloaded; the detail is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct TicketPageError(pub String);

/// What an organizer's ticket page shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TicketPage {
    /// Visible text, one line per block.
    pub text: String,
    /// Currency the shop declares in its page data, or `""`.
    pub currency: String,
}

/// Port: reading an organizer's ticket page (the Regional's registration link).
pub trait TicketPages: Send + Sync {
    fn read(&self, url: &str) -> Result<TicketPage, TicketPageError>;
}

/// The products read so far, their shop tags and their change history.
pub trait ProductStore {
    /// Every stored product, in the order first stored.
    fn stored(&mut self) -> Result<Vec<StoredProduct>, StoreError>;

    /// Stores the read; `announced` holds the keys (link, title) of the added products that were news.
    fn apply_diff(
        &mut self,
        diff: &Diff<i64, Product>,
        now: Timestamp,
        announced: &[(String, String)],
    ) -> Result<(), StoreError>;

    /// Every stored product with its history, in the order first stored.
    fn tracked(&mut self) -> Result<Vec<TrackedProduct>, StoreError>;

    /// When the latest read of the list was stored (`None` before the first).
    fn last_read(&mut self) -> Result<Option<Timestamp>, StoreError>;

    /// When `field` of a product last changed; `None` when it never did.
    fn last_change(
        &mut self,
        product_id: i64,
        field: &str,
    ) -> Result<Option<Timestamp>, StoreError>;

    /// A product's changes, newest first.
    fn changes(&mut self, product_id: i64) -> Result<Vec<DatedChange>, StoreError>;
}

/// Ticket prices per Regional, read from ticket pages.
pub trait TicketPriceStore {
    /// Every known price, by tournament ID.
    fn all(&mut self) -> Result<BTreeMap<i64, TicketPrice>, StoreError>;

    /// Stores the tournament's price, over any it had.
    fn put(&mut self, regional_id: i64, price: &TicketPrice) -> Result<(), StoreError>;
}

/// A unit of work with the products (Python's `uow.products`).
pub trait Products {
    fn products(&mut self) -> &mut dyn ProductStore;
}

/// A unit of work with the ticket prices (Python's `uow.prices`).
pub trait Prices {
    fn prices(&mut self) -> &mut dyn TicketPriceStore;
}
