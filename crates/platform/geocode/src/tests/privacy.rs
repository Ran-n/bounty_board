/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:08.079431
+ Revised: 	2026/12/15 16:19:27.670988
*/

//! `tests/adapters/test_nominatim_privacy.py`: the place the geocoder is asked about can be the user's home, so it
//! stays out of the log and of its errors.

use super::{PATH, geocoder};
use crate::NominatimGeocoder;
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::Route;
use bounty_board_stores::Geocoder;
use bounty_board_tcg_plus::test_server::Reply;
use serde_json::json;
use std::net::TcpListener;
use std::time::Duration;

const HOME: &str = "Rúa Secreta 12, Vigo, Spain";

fn private(text: &str) -> bool {
    !text.contains("Secreta") && !text.contains("Vigo")
}

#[test]
fn regression_a_match_is_not_logged_with_the_place_above_debug() {
    // "geocoded 'Rúa Secreta 12, Vigo, Spain' via ..." was logged at INFO, into the diagnostics' log files
    let found = json!([{"lat": "1", "lon": "2", "address": {"country_code": "es"}}]);
    let (geocoder, _server) = geocoder(move |_| Reply::new(200, found.to_string()));
    let (place, logs) = logs_at(tracing::Level::DEBUG, || geocoder.locate(HOME));
    assert!(place.expect("an answer").is_some());
    assert!(private(&logs), "{logs}");
    let lines: Vec<&str> = logs.lines().collect();
    assert!(!lines.is_empty());
    assert!(
        lines
            .iter()
            .all(|line| line.contains("DEBUG bounty_board::geocode:")),
        "{logs}"
    );
}

#[test]
fn regression_no_match_is_warned_without_the_place() {
    let (geocoder, _server) = geocoder(|_| Reply::new(200, "[]"));
    let (place, logs) = logs_at(tracing::Level::DEBUG, || geocoder.locate(HOME));
    assert_eq!(place, Ok(None));
    assert_eq!(logs.matches(" WARN ").count(), 1, "{logs}");
    assert!(private(&logs), "{logs}");
}

#[test]
fn regression_a_failure_does_not_quote_the_url_in_the_log_or_the_error() {
    // httpx's own text for a bad status quoted the whole URL, q=<the place> included
    for status in [403, 429, 500] {
        let (geocoder, _server) = geocoder(move |_| Reply::new(status, ""));
        let (failed, logs) = logs_at(tracing::Level::DEBUG, || geocoder.locate(HOME));
        let error = failed.expect_err("failed");
        assert!(private(&format!("{error}{logs}")), "{error} {logs}");
        assert!(
            error.to_string().contains(&format!("HTTP {status}")),
            "{error}"
        );
    }
}

#[test]
fn test_an_unreadable_answer_is_logged_without_the_place() {
    let (geocoder, _server) = geocoder(|_| Reply::new(200, r#"[{"lon": "1"}]"#));
    let (failed, logs) = logs_at(tracing::Level::DEBUG, || geocoder.locate(HOME));
    assert!(failed.is_err());
    assert!(private(&logs), "{logs}");
    assert!(logs.contains(" WARN "), "{logs}");
}

#[test]
fn test_a_network_failure_is_a_geocode_error_without_the_place() {
    // a port nothing listens on any more: every connection to it is refused
    let refused = TcpListener::bind("127.0.0.1:0")
        .expect("a free port")
        .local_addr()
        .expect("its address");
    let geocoder = NominatimGeocoder::new(&Route::Direct)
        .expect("a direct client")
        .at(&format!("http://{refused}{PATH}"))
        .with_min_interval(Duration::ZERO);
    let (failed, logs) = logs_at(tracing::Level::DEBUG, || geocoder.locate(HOME));
    let error = failed.expect_err("nothing listens");
    assert_eq!(error.to_string(), "Io: connection refused");
    assert!(private(&format!("{error}{logs}")), "{error} {logs}");
}
