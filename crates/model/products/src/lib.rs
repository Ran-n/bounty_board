/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.262175
+ Revised: 	2026/12/15 15:19:40.227613
*/

//! Products and prices: the official product list and its changes, release dates, and ticket prices read from
//! organizers' pages (the `ProductSource`, `ProductStore`, `TicketPriceStore` and `TicketPages` ports).

pub mod diff;
pub mod ports;
pub mod products;
pub mod ticket_prices;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use diff::diff_products;
pub use ports::{
    Prices, ProductSource, ProductStore, Products, TicketPage, TicketPageError, TicketPages,
    TicketPriceStore,
};
pub use products::{Product, ProductDetails, StoredProduct, TrackedProduct};
pub use ticket_prices::{PAGES_AT_ONCE, TicketPrices};
