/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.238305
+ Revised: 	2026/12/15 15:07:05.238305
*/

//! Fakes of the sources: the TCG+ search, the event pages and the geocoder.

use super::locked;
use crate::details::StoreEventDetails;
use crate::ports::{GeocodeError, Geocoder, StoreEventDetailSource, StoreEventSource, StoreSearch};
use crate::store_events::StoreListing;
use bounty_board_core::failures::SourceError;
use bounty_board_core::geo::{Coordinates, Place};
use std::collections::HashMap;
use std::sync::Mutex;

/// TCG+ search results; `result` may be an error to return. Searches are recorded.
#[derive(Debug)]
pub struct FakeStoreSource {
    pub result: Mutex<Result<StoreListing, SourceError>>,
    pub searches: Mutex<Vec<StoreSearch>>,
}

impl Default for FakeStoreSource {
    fn default() -> Self {
        Self {
            result: Mutex::new(Ok(StoreListing::default())),
            searches: Mutex::default(),
        }
    }
}

impl FakeStoreSource {
    /// The next searches return `listing`.
    pub fn returns(&self, listing: StoreListing) {
        *locked(&self.result) = Ok(listing);
    }

    /// The next searches fail with `error`.
    pub fn fails(&self, error: SourceError) {
        *locked(&self.result) = Err(error);
    }

    pub fn searched(&self) -> Vec<StoreSearch> {
        locked(&self.searches).clone()
    }
}

impl StoreEventSource for FakeStoreSource {
    fn search(&self, search: &StoreSearch) -> Result<StoreListing, SourceError> {
        locked(&self.searches).push(*search);
        locked(&self.result).clone()
    }
}

/// Event pages by TCG+ ID; a missing ID, or one mapped to an error, fails like an unreadable page. Reads are
/// recorded.
#[derive(Debug, Default)]
pub struct FakeStoreEventDetails {
    pub pages: Mutex<HashMap<i64, Result<StoreEventDetails, SourceError>>>,
    pub reads: Mutex<Vec<i64>>,
}

impl FakeStoreEventDetails {
    /// Event `event_id`'s page is `page` from now on.
    pub fn set(&self, event_id: i64, page: Result<StoreEventDetails, SourceError>) {
        locked(&self.pages).insert(event_id, page);
    }

    pub fn read_ids(&self) -> Vec<i64> {
        locked(&self.reads).clone()
    }
}

impl StoreEventDetailSource for FakeStoreEventDetails {
    fn details(&self, event_id: i64) -> Result<StoreEventDetails, SourceError> {
        locked(&self.reads).push(event_id);
        locked(&self.pages)
            .get(&event_id)
            .cloned()
            .unwrap_or_else(|| {
                Err(SourceError::Missing(format!(
                    "TCG+ event {event_id}: HTTP 404"
                )))
            })
    }
}

/// `places` maps a query to what it finds; every query is recorded, and `error` fails them all.
#[derive(Debug, Default)]
pub struct FakeGeocoder {
    pub places: Mutex<HashMap<String, Place>>,
    pub error: Mutex<Option<GeocodeError>>,
    pub queries: Mutex<Vec<String>>,
}

impl FakeGeocoder {
    /// `query` finds `(latitude, longitude)` in `country` (empty: none given).
    pub fn place(&self, query: &str, (latitude, longitude): (f64, f64), country: &str) {
        let place = Place {
            coordinates: Coordinates::new(latitude, longitude),
            country: country.to_owned(),
        };
        locked(&self.places).insert(query.to_owned(), place);
    }

    pub fn fail_with(&self, error: GeocodeError) {
        *locked(&self.error) = Some(error);
    }

    pub fn asked(&self) -> Vec<String> {
        locked(&self.queries).clone()
    }
}

impl Geocoder for FakeGeocoder {
    fn locate(&self, query: &str) -> Result<Option<Place>, GeocodeError> {
        locked(&self.queries).push(query.to_owned());
        if let Some(error) = locked(&self.error).clone() {
            return Err(error);
        }
        Ok(locked(&self.places).get(query).cloned())
    }
}
