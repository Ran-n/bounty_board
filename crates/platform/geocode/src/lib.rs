/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.706641
+ Revised: 	2026/12/15 15:07:08.349141
*/

//! Nominatim geocoding of venues and the home address, at most one request a second as its policy asks.
//!
//! Nominatim's usage policy: at most one request per second and an identifying User-Agent
//! (`bounty_board_http::GEOCODER_USER_AGENT`). Results are cached by the caller (`model/stores`' venue
//! geocoding), so each venue is looked up once. Venue strings often carry street details Nominatim can't resolve,
//! so shorter fallbacks are tried ([`candidate_queries`]). The match's country comes from its address details.
//!
//! The place asked for can be the user's home: it is never logged or put in an error, only counted. Log lines go
//! to the `bounty_board::geocode` target.

mod geocoder;
mod queries;

#[cfg(test)]
mod tests;

pub use geocoder::{MIN_INTERVAL, NOMINATIM_URL, NominatimGeocoder};
pub use queries::candidate_queries;

/// The log target of this crate.
const TARGET: &str = "bounty_board::geocode";
