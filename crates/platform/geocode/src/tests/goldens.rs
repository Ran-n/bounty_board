/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.912692
+ Revised: 	2026/12/23 04:18:08.511427
*/

//! The differential goldens of the geocoder (`scripts/goldens/a3.py` at tag `v1.0.0`): the fallback queries
//! (`goldens/candidate_queries.json`) and what Nominatim's answers become (`goldens/nominatim_answers.json`).

use crate::candidate_queries;
use bounty_board_core::geo::Place;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::python::repr::float_repr;
use bounty_board_http::testing::Reply;
use bounty_board_stores::Geocoder;
use serde_json::{Value, json};

#[test]
fn golden_candidate_queries() {
    let text = include_str!("../../goldens/candidate_queries.json");
    let golden: Value = serde_json::from_str(text).expect("the golden is JSON");
    let cases = golden.as_array().expect("a list");
    assert!(!cases.is_empty());
    for case in cases {
        let venue = case["venue"].as_str().expect("a venue");
        let want: Vec<&str> = case["queries"]
            .as_array()
            .expect("queries")
            .iter()
            .map(|query| query.as_str().expect("a query"))
            .collect();
        assert_eq!(candidate_queries(venue), want, "{venue:?}");
    }
}

/// What the Python geocoder made of each answer (`goldens/nominatim_answers.json`): the place, the error in its
/// words and its warnings, against the Rust geocoder over a local Nominatim answering the same bytes.
#[test]
fn golden_nominatim_answers() {
    let golden: Value = serde_json::from_str(include_str!("../../goldens/nominatim_answers.json"))
        .expect("the golden is JSON");
    let cases = golden.as_array().expect("a list");
    assert!(!cases.is_empty());
    for case in cases {
        let body = body(case);
        let (geocoder, _server) = super::geocoder(move |_| Reply::new(200, body.clone()));
        let (located, logs) = logs_at(tracing::Level::WARN, || geocoder.locate("Vigo"));
        match located {
            Ok(place) => assert_eq!(
                case.get("place"),
                Some(&place_json(place.as_ref())),
                "{case}"
            ),
            Err(error) => assert_eq!(Some(error.0.as_str()), failure(case).as_deref(), "{case}"),
        }
        for line in case["logged"].as_array().expect("logged") {
            let line = line.as_str().expect("a log line");
            assert!(logs.contains(line), "{case}: {logs}");
        }
    }
}

/// The case's body: its text as UTF-8, or its bytes written in hex.
fn body(case: &Value) -> Vec<u8> {
    if let Some(text) = case["body"].as_str() {
        return text.as_bytes().to_vec();
    }
    let hex = case["body_hex"].as_str().expect("a body");
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex"))
        .collect()
}

fn place_json(place: Option<&Place>) -> Value {
    place.map_or(Value::Null, |place| {
        json!([
            float_repr(place.coordinates.latitude),
            float_repr(place.coordinates.longitude),
            place.country
        ])
    })
}

/// The error the case ends with in Rust: Python's own, or for one Python let through (a float overflow), that
/// error as an unreadable answer (docs/design-decisions.md, "Odd answers in Python's words", 2026-12-15).
fn failure(case: &Value) -> Option<String> {
    case["error"].as_str().map(str::to_owned).or_else(|| {
        case["escaped"]
            .as_str()
            .map(|escaped| format!("unreadable answer from Nominatim ({escaped})"))
    })
}
