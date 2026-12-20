/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.305470
+ Revised: 	2026/12/20 01:12:03.795408
*/

//! TCG+ (`serde`): the store event search and details (read side), and the player account that enters and
//! withdraws, one write at a time, with every refusal in words (write side).
//!
//! The read side needs no account: [`TcgPlusEvents`] searches the store events around a point and
//! [`TcgPlusEventDetails`] reads one event's page, both through a [`PageReader`] (the app's HTTP client). TCG+'s
//! answers are read as the Python app read them (`model/core`'s `python`, `values`, `isoformat`, `fee`): loose types,
//! Python's number and date grammars, and an odd event skipped with a warning rather than losing the page.
//! Where Python's numbers and dates reach further than an `i64` and jiff, a count or other quantity past an
//! `i64` is read as the nearest one, an instant after 9999-12-30 22:00 UTC as that instant (both with a warning),
//! and an event or page whose ID is past an `i64` is unreadable (`values`; `goldens/extremes.json` holds them to
//! Python's values). Answers are read as Python's `json.loads` reads them (`python::json`): `NaN`, the infinities and
//! integers of any length included, and a text it refuses is refused in its words.
//! Log lines go to the `bounty_board::tcg_plus` target and never carry the user's home position.

pub mod account;
mod api;
pub mod details;
pub mod fee;
pub mod isoformat;
pub mod page;
pub mod parser;
pub mod reader;
pub mod refusals;
pub mod source;
pub mod values;

#[cfg(test)]
mod tests;

pub use account::{TcgPlusAccounts, TcgPlusRefusal, account_id, answer_items};
pub use api::API_BASE_URL;
pub use details::{MASTER_RETRY, TcgPlusEventDetails};
pub use reader::PageReader;
pub use source::TcgPlusEvents;

/// The log target of this crate.
const TARGET: &str = "bounty_board::tcg_plus";
