/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.851014
+ Revised: 	2026/12/20 01:12:04.901234
*/

//! [`StoreEventSource`] for Bandai TCG+: its public event search, the one the TCG+ website itself uses. No account
//! is needed.
//!
//! The search is narrowed to the wanted radius around a point (the TCG+ website only offers 5, 10, 25 and 50 km,
//! but the API takes any); that point is the user's home, so the request's query string is never logged or put
//! in an error (`platform/http` leaves it out). Results come in pages of [`PAGE_SIZE`]; at most [`MAX_PAGES`] are
//! read per search, and the listing is flagged incomplete when that wasn't enough.

use crate::TARGET;
use crate::api::API_BASE_URL;
use crate::parser::parse_event_list;
use crate::reader::PageReader;
use bounty_board_core::failures::SourceError;
use bounty_board_core::python::json::read_json;
use bounty_board_core::python::repr::float_repr;
use bounty_board_stores::{StoreEvent, StoreEventSource, StoreListing, StoreSearch};
use std::collections::HashMap;
use std::sync::Arc;

/// The search's address under [`API_BASE_URL`].
pub const EVENT_LIST_PATH: &str = "/user/event/list";
/// TCG+ `game_title_id` of the ONE PIECE CARD GAME (English).
pub const ONE_PIECE_EN: i64 = 4;
pub const PAGE_SIZE: i64 = 100;
pub const MAX_PAGES: i64 = 10;

/// The TCG+ event search.
pub struct TcgPlusEvents {
    reader: Arc<dyn PageReader>,
    pub(crate) url: String,
}

impl TcgPlusEvents {
    pub fn new(reader: Arc<dyn PageReader>) -> Self {
        Self::at(reader, &format!("{API_BASE_URL}{EVENT_LIST_PATH}"))
    }

    /// The search at another address (tests serve one on 127.0.0.1).
    pub fn at(reader: Arc<dyn PageReader>, url: &str) -> Self {
        Self {
            reader,
            url: url.to_owned(),
        }
    }

    pub(crate) fn page(
        &self,
        query: &str,
        offset: i64,
    ) -> Result<(Vec<StoreEvent>, i64), SourceError> {
        let text = self
            .reader
            .fetch(&format!("{}?{query}&offset={offset}", self.url))?;
        let payload = read_json(&text)
            .map_err(|error| SourceError::Layout(format!("TCG+ event search: {error}")))?;
        parse_event_list(&payload)
            .map_err(|error| SourceError::Layout(format!("TCG+ event search: {error}")))
    }
}

/// The search's query, in the order the Python app sent it (the offset last).
fn query(search: &StoreSearch) -> String {
    format!(
        "game_title_id={ONE_PIECE_EN}&current_lat={}&current_lng={}&start_date={}&end_date={}&limit={PAGE_SIZE}&order=1&distance={}",
        float_repr(search.centre.latitude),
        float_repr(search.centre.longitude),
        search.first_day,
        search.last_day,
        search.radius_km
    )
}

impl StoreEventSource for TcgPlusEvents {
    fn search(&self, search: &StoreSearch) -> Result<StoreListing, SourceError> {
        let query = query(search);
        let mut events: Vec<StoreEvent> = Vec::new();
        let mut places: HashMap<i64, usize> = HashMap::new();
        for number in 0..MAX_PAGES {
            let (found, total) = self.page(&query, number * PAGE_SIZE)?;
            for event in found {
                match places.get(&event.id) {
                    Some(at) => events[*at] = event, // a later page's copy, in the first one's place
                    None => {
                        places.insert(event.id, events.len());
                        events.push(event);
                    }
                }
            }
            if (number + 1) * PAGE_SIZE >= total {
                tracing::info!(target: TARGET, "TCG+: {} store events ({total} results)", events.len());
                return Ok(StoreListing {
                    events,
                    complete: true,
                });
            }
        }
        tracing::warn!(
            target: TARGET,
            "TCG+: more than {} results; read the first {}",
            MAX_PAGES * PAGE_SIZE,
            events.len()
        );
        Ok(StoreListing {
            events,
            complete: false,
        })
    }
}
