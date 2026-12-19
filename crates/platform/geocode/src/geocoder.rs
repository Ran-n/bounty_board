/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.740885
+ Revised: 	2026/12/15 19:32:35.451733
*/

//! The geocoder: Nominatim's search, one request at a time and at least [`MIN_INTERVAL`] apart, each fallback
//! query of a venue in turn until one matches.
//!
//! Each query is sent once, as the Python app sent it (a plain `httpx` get, no `http_retry`): a 429 is Nominatim
//! asking for fewer requests, and a second try within the same second would break the interval its policy asks
//! for. The app's HTTP client tries every read again, so the geocoder has a client of its own whose retries are
//! stopped from the start ([`bounty_board_http::Stopper`]).

use crate::TARGET;
use crate::queries::candidate_queries;
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_http::{Client, Error, GEOCODER_USER_AGENT, Request, Response, Route, Timeouts};
use bounty_board_stores::{GeocodeError, Geocoder};
use bounty_board_tcg_plus::json::{as_text, read_json_bytes};
use bounty_board_tcg_plus::python_text::{python_str, type_name};
use bounty_board_tcg_plus::values::{Unreadable, python_float_of, truthy};
use serde_json::Value;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Nominatim's search.
pub const NOMINATIM_URL: &str = "https://nominatim.openstreetmap.org/search";
/// The least time between two requests (the policy's one second, and a margin).
pub const MIN_INTERVAL: Duration = Duration::from_millis(1100);
/// How long each step of a request may take.
const TIMEOUT: Duration = Duration::from_secs(20);

type Sleep = Arc<dyn Fn(Duration) + Send + Sync>;

/// Geocoding through OpenStreetMap Nominatim.
pub struct NominatimGeocoder {
    client: Client,
    pub(crate) url: String,
    pub(crate) min_interval: Duration,
    /// When the last request ended; held while a request is made, so requests go one at a time.
    last_request: Mutex<Option<Instant>>,
    sleep: Sleep,
}

impl NominatimGeocoder {
    /// A geocoder going out by `route` (the app's proxy setting); `Err` when the proxy address can't be used.
    pub fn new(route: &Route) -> Result<Self, Error> {
        let client = Client::new(route)?;
        client.stopper().stop(); // one try per query: never a second one
        Ok(Self {
            client,
            url: NOMINATIM_URL.to_owned(),
            min_interval: MIN_INTERVAL,
            last_request: Mutex::new(None),
            sleep: Arc::new(std::thread::sleep),
        })
    }

    /// The same geocoder asking another address (tests serve one on 127.0.0.1).
    pub fn at(mut self, url: &str) -> Self {
        url.clone_into(&mut self.url);
        self
    }

    /// The same geocoder with another least time between requests.
    pub fn with_min_interval(mut self, interval: Duration) -> Self {
        self.min_interval = interval;
        self
    }

    /// The same geocoder waiting another way (tests record the waits instead).
    pub fn with_sleep(mut self, sleep: impl Fn(Duration) + Send + Sync + 'static) -> Self {
        self.sleep = Arc::new(sleep);
        self
    }

    /// The first match of `query` (one at a time, waiting out the interval), or `None`.
    fn search(&self, query: &str) -> Result<Option<Place>, GeocodeError> {
        let results = {
            let mut last = self
                .last_request
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(wait) =
                last.and_then(|at| (at + self.min_interval).checked_duration_since(Instant::now()))
            {
                (self.sleep)(wait);
            }
            let answer = self.ask(query);
            *last = Some(Instant::now());
            answer?
        };
        if !truthy(&results) {
            return Ok(None);
        }
        best_match(&results).map(Some).map_err(|why| {
            let why = why.name_and_text();
            tracing::warn!(target: TARGET, "geocoding gave an unreadable answer: {why}");
            GeocodeError(format!("unreadable answer from Nominatim ({why})"))
        })
    }

    /// Nominatim's answer to `query`, as JSON. Its own failures never quote the address, whose query is the place.
    fn ask(&self, query: &str) -> Result<Value, GeocodeError> {
        let params = [
            ("q", query),
            ("format", "jsonv2"),
            ("limit", "1"),
            ("addressdetails", "1"),
        ];
        let url = url::Url::parse_with_params(&self.url, params)
            .map_err(|error| failed(&format!("InvalidURL: {error}")))?;
        let request = Request::get(url.as_str())
            .header("user-agent", GEOCODER_USER_AGENT)
            .timeouts(Timeouts::all(TIMEOUT));
        let answer = self
            .client
            .send(&request)
            .and_then(Response::error_unless_success)
            .map_err(|error| failed(&error.reason().to_string()))?;
        read_json_bytes(answer.bytes()).map_err(|refused| failed(&refused.to_string()))
    }
}

/// Python's `AttributeError` for `value.get`: only an object (a `dict`) has one.
fn no_get(value: &Value) -> Unreadable {
    Unreadable::Attribute(format!(
        "{} object has no attribute 'get'",
        type_name(value)
    ))
}

fn failed(reason: &str) -> GeocodeError {
    tracing::warn!(target: TARGET, "geocoding failed: {reason}");
    GeocodeError(reason.to_owned())
}

/// The place the first result names, read as Python read it: `results[0]`, its `address.country_code` (upper
/// case; empty without address details), its `lat` and `lon`.
fn best_match(results: &Value) -> Result<Place, Unreadable> {
    let best = match results {
        Value::Array(items) => &items[0], // not empty: the answer is true
        Value::Object(_) => return Err(Unreadable::Key("0".to_owned())),
        // a text's first character, which has no `get` either
        text if as_text(text).is_some() => return Err(no_get(text)),
        other => {
            return Err(Unreadable::Type(format!(
                "{} object is not subscriptable",
                type_name(other)
            )));
        }
    };
    let Value::Object(best) = best else {
        return Err(no_get(best));
    };
    let country = match best.get("address") {
        Some(address) if truthy(address) => {
            let Value::Object(address) = address else {
                return Err(no_get(address));
            };
            address
                .get("country_code")
                .map_or_else(String::new, python_str)
                .to_uppercase()
        }
        _ => String::new(),
    };
    let coordinate = |name: &str| {
        let value = best.get(name).ok_or_else(|| Unreadable::key(name))?;
        python_float_of(value)
    };
    Ok(Place {
        coordinates: Coordinates::new(coordinate("lat")?, coordinate("lon")?),
        country,
    })
}

impl Geocoder for NominatimGeocoder {
    /// Where `query` is (and its country), or `None` when no fallback query matches.
    fn locate(&self, query: &str) -> Result<Option<Place>, GeocodeError> {
        let candidates = candidate_queries(query);
        for (number, candidate) in candidates.iter().enumerate() {
            if let Some(found) = self.search(candidate)? {
                tracing::debug!(target: TARGET, "geocoded via query {} of {}", number + 1, candidates.len());
                return Ok(Some(found));
            }
        }
        tracing::warn!(target: TARGET, "no geocoding match among {} queries", candidates.len());
        Ok(None)
    }
}
