/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.994187
+ Revised: 	2026/12/15 19:32:35.600379
*/

//! `tests/adapters/test_nominatim.py`: the fallback queries, what a match, no match and a failure become, the
//! identity sent and the wait between requests.

use super::{PATH, geocoder};
use crate::{NominatimGeocoder, candidate_queries};
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::{Route, VERSION};
use bounty_board_stores::Geocoder;
use bounty_board_tcg_plus::test_server::Reply;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn found(body: Value) -> Reply {
    Reply::new(200, body.to_string())
}

#[test]
fn test_candidate_queries_shorten_and_dedupe() {
    assert_eq!(
        candidate_queries("Hall, Street 1, Elx, Spain"),
        [
            "Hall, Street 1, Elx, Spain",
            "Street 1, Elx, Spain",
            "Elx, Spain"
        ]
    );
    assert_eq!(candidate_queries("Vigo, Spain"), ["Vigo, Spain"]);
    assert!(candidate_queries("").is_empty());
}

#[test]
fn test_candidate_queries_drop_rooms_from_the_venue_name() {
    let cases = [
        (
            "Niagara Falls Convention Centre - Peller Estates Ballroom ABCD",
            "Niagara Falls Convention Centre",
        ),
        (
            "Oklahoma City Convention Center Exhibit Hall D",
            "Oklahoma City Convention Center",
        ),
        ("Hilton Ballroom 3, Leeds, UK", "Hilton, Leeds, UK"),
        ("Grand Hotel Salon B", "Grand Hotel"),
    ];
    for (venue, fallback) in cases {
        assert_eq!(
            candidate_queries(venue)[1],
            fallback,
            "tried before dropping to City, Country"
        );
    }
}

#[test]
fn test_candidate_queries_keep_words_that_only_start_like_a_room() {
    assert_eq!(
        candidate_queries("Hallmark Centre, Leeds, UK"),
        ["Hallmark Centre, Leeds, UK", "Leeds, UK"]
    );
}

#[test]
fn test_falls_back_to_shorter_query() {
    let asked = AtomicUsize::new(0);
    let (geocoder, server) = geocoder(move |_| match asked.fetch_add(1, Ordering::SeqCst) {
        0 => found(json!([])),
        _ => found(json!([{"lat": "38.26", "lon": "-0.70", "address": {"country_code": "es"}}])),
    });
    let place = geocoder
        .locate("Hall, Street 1, Elx, Spain")
        .expect("an answer");
    let elx = Place {
        coordinates: Coordinates::new(38.26, -0.70),
        country: "ES".to_owned(),
    };
    assert_eq!(place, Some(elx));
    let requests = server.requests();
    assert!(
        requests[0]
            .header("user-agent")
            .expect("a user agent")
            .starts_with("bounty_board/")
    );
    assert_eq!(
        requests[1].param("q").as_deref(),
        Some("Street 1, Elx, Spain")
    );
    assert_eq!(requests[1].param("addressdetails").as_deref(), Some("1"));
    assert_eq!(requests[1].path(), PATH);
}

#[test]
fn test_match_without_address_details_has_no_country() {
    let (geocoder, _server) = geocoder(|_| found(json!([{"lat": "1", "lon": "2"}])));
    let place = Place {
        coordinates: Coordinates::new(1.0, 2.0),
        country: String::new(),
    };
    assert_eq!(geocoder.locate("Somewhere"), Ok(Some(place)));
}

#[test]
fn test_not_found() {
    let (geocoder, _server) = geocoder(|_| found(json!([])));
    assert_eq!(geocoder.locate("Atlantis, Ocean"), Ok(None));
}

#[test]
fn test_service_errors_raise() {
    let (geocoder, server) = geocoder(|_| Reply::new(429, ""));
    assert!(geocoder.locate("Vigo, Spain").is_err());
    assert_eq!(server.count(PATH), 1, "one request, as Python's plain get");
    let (geocoder, _server) = super::geocoder(|_| Reply::new(200, "not json"));
    assert_eq!(
        geocoder.locate("Vigo, Spain").expect_err("not JSON").0,
        "JSONDecodeError: Expecting value: line 1 column 1 (char 0)"
    );
}

#[test]
fn regression_a_redirect_is_an_error_as_python_raise_for_status_makes_it() {
    // httpx's raise_for_status refuses every answer outside 2xx, a redirect included; the Rust check let a 3xx
    // through as an empty place.
    for status in [301, 302, 304] {
        let (geocoder, server) = geocoder(move |_| Reply::new(status, ""));
        let error = geocoder
            .locate("Vigo, Spain")
            .expect_err("a redirect is no place");
        assert!(
            error.0.starts_with(&format!("HTTP {status} ")),
            "{status}: {}",
            error.0
        );
        assert_eq!(server.count(PATH), 1, "{status}: asked once");
    }
}

#[test]
fn regression_an_unreadable_answer_is_a_geocode_error() {
    // a JSON error object or a result without usable coordinates escaped as KeyError/TypeError/ValueError
    let bodies = [
        (
            json!({"error": {"code": 400, "message": "bad"}}),
            "KeyError: 0",
        ),
        (json!([{"lon": "1"}]), "KeyError: 'lat'"),
        (
            json!([{"lat": "north", "lon": "1"}]),
            "ValueError: could not convert string to float: 'north'",
        ),
        (
            json!([{"lat": null, "lon": "1"}]),
            "TypeError: float() argument must be a string or a real number, not 'NoneType'",
        ),
        (
            json!(["not an object"]),
            "AttributeError: 'str' object has no attribute 'get'",
        ),
    ];
    for (body, why) in bodies {
        let answer = body.clone();
        let (geocoder, _server) = geocoder(move |_| found(answer.clone()));
        let (located, logs) = logs_at(tracing::Level::WARN, || geocoder.locate("Vigo, Spain"));
        let error = located.expect_err("unreadable");
        assert_eq!(
            error.0,
            format!("unreadable answer from Nominatim ({why})"),
            "{body}"
        );
        assert!(
            logs.contains(&format!("geocoding gave an unreadable answer: {why}")),
            "{body}: {logs}"
        );
    }
}

#[test]
fn regression_the_user_agent_carries_the_installed_version() {
    // the User-Agent said bounty_board/0.1 whatever version was running
    let (geocoder, server) = geocoder(|_| found(json!([])));
    geocoder.locate("Vigo, Spain").expect("an answer");
    let agent = server.requests()[0]
        .header("user-agent")
        .expect("a user agent")
        .to_owned();
    assert_eq!(
        agent,
        format!("bounty_board/{VERSION} (event watcher; ran.hash@proton.me)")
    );
    assert!(!agent.contains("/0.1 "));
}

#[test]
fn test_waits_out_the_minimum_interval_between_requests() {
    let slept: Arc<Mutex<Vec<Duration>>> = Arc::default();
    let record = Arc::clone(&slept);
    let (_, server) = geocoder(|_| found(json!([])));
    let slow = NominatimGeocoder::new(&Route::Direct)
        .expect("a direct client")
        .at(&server.url(PATH))
        .with_min_interval(Duration::from_secs(1000))
        .with_sleep(move |wait| record.lock().expect("slept").push(wait));
    slow.locate("Vigo, Spain").expect("an answer");
    slow.locate("Vigo, Spain").expect("an answer");
    let slept = slept.lock().expect("slept");
    assert!(!slept.is_empty());
    assert!(
        slept
            .iter()
            .all(|wait| *wait > Duration::ZERO && *wait <= Duration::from_secs(1000))
    );
}

#[test]
fn unit_the_real_geocoder_asks_nominatim_a_second_apart() {
    let geocoder = NominatimGeocoder::new(&Route::Direct).expect("a client");
    assert_eq!(geocoder.url, crate::NOMINATIM_URL);
    assert_eq!(geocoder.min_interval, crate::MIN_INTERVAL);
}

#[test]
fn unit_answers_that_are_not_a_list_of_places_are_unreadable() {
    let bodies = [
        (
            json!("a text"),
            "AttributeError: 'str' object has no attribute 'get'",
        ),
        (json!(5), "TypeError: 'int' object is not subscriptable"),
        (
            json!([{"lat": "1", "lon": "2", "address": "Spain"}]),
            "AttributeError: 'str' object has no attribute 'get'",
        ),
        (
            json!([{"lat": "1", "lon": "2", "address": [1]}]),
            "AttributeError: 'list' object has no attribute 'get'",
        ),
    ];
    for (body, why) in bodies {
        let answer = body.clone();
        let (geocoder, _server) = geocoder(move |_| found(answer.clone()));
        let error = geocoder.locate("Vigo, Spain").expect_err("unreadable");
        assert_eq!(
            error.0,
            format!("unreadable answer from Nominatim ({why})"),
            "{body}"
        );
    }
    for empty in [json!({}), json!(""), json!(0), json!(null)] {
        let (geocoder, _server) = geocoder(move |_| found(empty.clone()));
        assert_eq!(geocoder.locate("Vigo"), Ok(None));
    }
    let coded = json!([{"lat": "1", "lon": "2", "address": {"country_code": null}}]);
    let (geocoder, _server) = geocoder(move |_| found(coded.clone()));
    let place = geocoder
        .locate("Vigo")
        .expect("an answer")
        .expect("a place");
    assert_eq!(place.country, "NONE", "Python's str(None), upper case");
}

#[test]
fn regression_each_query_is_sent_once_whatever_the_answer() {
    // the app's HTTP client tried a 429, 502, 503 or 504 again: within Nominatim's one second, and a 429 is it
    // asking for fewer requests. Python sent one plain request per query.
    for status in [429, 502, 503, 504] {
        let (geocoder, server) = geocoder(move |_| Reply::new(status, ""));
        let (failed, logs) = logs_at(tracing::Level::DEBUG, || {
            geocoder.locate("Street 1, Elx, Spain")
        });
        let error = failed.expect_err("failed");
        assert!(
            error.0.starts_with(&format!("HTTP {status} ")),
            "{status}: {error}"
        );
        assert_eq!(server.count(PATH), 1, "{status}: {logs}");
        assert!(!logs.contains("trying again in"), "{logs}");
    }
}

#[test]
fn test_numbers_only_python_reads_are_read_as_python_reads_them() {
    // Python's `response.json()` reads NaN and the infinities; a coordinate that is one is still a coordinate
    let (geocoder, _server) = geocoder(|_| {
        Reply::new(
            200,
            r#"[{"lat": NaN, "lon": Infinity, "address": {"country_code": "es"}}]"#,
        )
    });
    let place = geocoder
        .locate("Vigo, Spain")
        .expect("an answer")
        .expect("a match");
    assert!(place.coordinates.latitude.is_nan());
    assert_eq!(place.coordinates.longitude, f64::INFINITY);
    assert_eq!(place.country, "ES");
    let (geocoder, _server) = geocoder_answering(r#"[{"lat": 1, "lon": 1e400}]"#);
    let place = geocoder
        .locate("Vigo, Spain")
        .expect("an answer")
        .expect("a match");
    assert_eq!(place.coordinates.longitude, f64::INFINITY);
    let (geocoder, _server) =
        geocoder_answering(&format!(r#"[{{"lat": 1, "lon": 1{}}}]"#, "0".repeat(400)));
    let error = geocoder
        .locate("Vigo, Spain")
        .expect_err("too large for a float");
    // Python let the OverflowError through, out of the geocoder; here it is an unreadable answer
    // (docs/design-decisions.md, "Odd answers in Python's words", 2026-12-15)
    assert_eq!(
        error.0,
        "unreadable answer from Nominatim (OverflowError: int too large to convert to float)"
    );
}

#[test]
fn test_an_answer_that_is_not_utf8_is_a_geocode_error() {
    let (geocoder, _server) = geocoder(|_| Reply::bytes(200, [b'[', 0xff, b']']));
    let error = geocoder.locate("Vigo, Spain").expect_err("not UTF-8");
    assert_eq!(
        error.0,
        "UnicodeDecodeError: 'utf-8' codec can't decode byte 0xff in position 1: invalid start byte"
    );
}

fn geocoder_answering(
    body: &str,
) -> (
    NominatimGeocoder,
    bounty_board_tcg_plus::test_server::Server,
) {
    let body = body.to_owned();
    geocoder(move |_| Reply::new(200, body.clone()))
}

#[test]
fn unit_an_address_or_a_proxy_that_cant_be_used_is_an_error() {
    let geocoder = NominatimGeocoder::new(&Route::Direct)
        .expect("a direct client")
        .at("not an address");
    let error = geocoder.locate("Vigo, Spain").expect_err("no address");
    assert!(error.0.starts_with("InvalidURL: "), "{error}");
    assert!(!error.0.contains("Vigo"), "{error}");
    assert!(NominatimGeocoder::new(&Route::Proxy("socks9://[".to_owned())).is_err());
}
