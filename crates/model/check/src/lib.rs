/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.091340
+ Revised: 	2026/12/20 14:46:01.661124
*/

//! The checks that tie the model together: the scheduler, the official site, store events and products checks and
//! the alerts they raise, the board's read model, background lookups and the diagnostics.
//!
//! - [`check_site`]: one check of the official site, the store events and the product list (Python's
//!   `application/check_site.py`), with [`outlet`] where its alerts go.
//! - [`store_events`] and [`products`]: the store events near home and the product list, each read on its own
//!   or in a check, and their timed alerts; [`product_pictures`]: the local copies of the products' pictures.
//! - [`scheduler`]: the background worker (checks, timed alerts, lookups, the new-version check).
//! - [`board`] and [`board_filters`]: what the window shows; [`recency`]: the NEW and CHANGED flags.
//! - [`list_controls`]: the order and the player filter the list tabs share; [`card_rows`]: how they lay out cards.
//! - [`event_list`], [`product_list`] and [`product_card`]: what the All events and Products tabs show.
//! - [`diagnostics`]: the zip to attach to a problem report.

pub mod board;
pub mod board_filters;
pub mod bug;
pub mod card_rows;
pub mod check_site;
pub mod diagnostics;
pub mod event_list;
pub mod header;
pub mod list_controls;
pub mod outlet;
pub mod product_card;
pub mod product_list;
pub mod product_pictures;
pub mod products;
pub mod recency;
pub mod scheduler;
pub mod source_update;
pub mod store_events;

#[cfg(test)]
mod tests;

pub use board::{Board, LATEST_ALERTS, RegionalView, StoreEventView};
pub use board_filters::{RegionalFilter, filter_regionals, group_by_month, group_by_place};
pub use card_rows::{CardBadge, CardRow, card_rows, columns_for};
pub use check_site::{CheckReport, CheckSite, PAGES_AT_ONCE, SiteCheck, SiteCheckParts};
pub use diagnostics::{Diagnostics, DiagnosticsResult, masked_settings};
pub use event_list::{EventGroup, EventList, event_badges};
pub use header::{Activity, CheckLog, Reading, Tone};
pub use outlet::{AlertOutlet, TimedSource};
pub use product_list::{ProductGroup, ProductList, ProductReading};
pub use product_pictures::ProductPictures;
pub use products::{ProductView, ProductWatch};
pub use recency::{RECENT, Recency};
pub use scheduler::{Lookup, Lookups, Scheduler, SchedulerParts};
pub use source_update::{SourceRefresh, SourceUpdate};
pub use store_events::{EntryBook, StoreWatch};
