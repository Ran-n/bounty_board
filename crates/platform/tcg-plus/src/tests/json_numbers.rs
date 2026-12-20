/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 16:19:35.068229
+ Revised: 	2026/12/20 01:12:12.146582
*/

//! The numbers only Python's `json.loads` reads (`NaN`, the infinities, a float past the largest, an integer of any
//! length) and strings that only look like them: `goldens/json_numbers.json` holds what the Python app read from
//! answers carrying them, field by field; and the starts a change to summer time skips (`goldens/event_list.json`).

use super::goldens::{cases, details_json, event_json, golden};
use crate::page::{parse_event_details, parse_format_names};
use crate::parser::{parse_event, parse_event_list};
use crate::values::whole_number;
use bounty_board_core::python::json::read_json;
use bounty_board_core::python::json::{python_repr, python_str};
use bounty_board_core::python::repr::float_repr;
use bounty_board_core::python::values::python_float_of;
use serde_json::{Value, json};

const JSON_NUMBERS: &str = include_str!("../../goldens/json_numbers.json");
const EVENT_LIST: &str = include_str!("../../goldens/event_list.json");

fn text(case: &Value) -> Value {
    read_json(case["text"].as_str().expect("a text")).expect("Python read it")
}

/// Python's outcome (`{"value": …}` or `{"error": …}`) against Rust's.
fn same<T: std::fmt::Debug, E: std::fmt::Debug>(
    case: &Value,
    outcome: &Value,
    got: Result<T, E>,
    shown: impl Fn(&T) -> Value,
) {
    match (outcome.get("value"), got) {
        (Some(want), Ok(got)) => assert_eq!(shown(&got), *want, "{case}"),
        (None, Err(_)) => {}
        (want, got) => panic!("{case}: Python {want:?}, Rust {got:?}"),
    }
}

#[test]
fn golden_events_with_numbers_only_python_reads() {
    let golden = golden(JSON_NUMBERS);
    for case in cases(&golden, "events") {
        let got = parse_event(&text(case));
        same(case, case, got, |event| {
            event.as_ref().map_or(Value::Null, event_json)
        });
    }
}

#[test]
fn golden_event_lists_with_numbers_only_python_reads() {
    let golden = golden(JSON_NUMBERS);
    for case in cases(&golden, "lists") {
        let got = parse_event_list(&text(case));
        same(case, case, got, |(events, total)| {
            let events: Vec<Value> = events.iter().map(event_json).collect();
            json!({"events": events, "total": total})
        });
    }
}

#[test]
fn golden_event_pages_with_numbers_only_python_reads() {
    let golden = golden(JSON_NUMBERS);
    for case in cases(&golden, "pages") {
        let answer = text(case);
        let body = answer["success"].as_object().expect("a body");
        let mut asked: Vec<Vec<i64>> = Vec::new();
        let got = parse_event_details(body, &mut |ids| {
            asked.push(ids.to_vec());
            ids.iter().map(|id| format!("format {id}")).collect()
        });
        // the same fields read first: the error names the same one, and the formats are named only past it
        assert_eq!(json!(asked), case["asked"], "{case}");
        if let (Some(want), Err(got)) = (case["message"].as_str(), &got) {
            // a layout error's text, or the repr of what Python let through, inside the layout error
            assert!(got.to_string().contains(want), "{case}: Rust {got}");
        }
        same(case, case, got, details_json);
    }
    for case in cases(&golden, "masters") {
        let master = text(case);
        let got = parse_format_names(master.as_object().expect("master data"));
        same(case, case, got, |names| {
            let mut names: Vec<(i64, String)> = names.clone().into_iter().collect();
            names.sort();
            json!(names)
        });
    }
}

#[test]
fn golden_numbers_only_python_reads_on_their_own() {
    let golden = golden(JSON_NUMBERS);
    for case in cases(&golden, "values") {
        let value = read_json(case["token"].as_str().expect("a token")).expect("Python read it");
        assert_eq!(
            python_str(&value),
            case["str"].as_str().expect("str"),
            "{case}"
        );
        assert_eq!(
            python_repr(&value),
            case["repr"].as_str().expect("repr"),
            "{case}"
        );
        // Python's whole number exactly when it fits an i64, the nearest i64 when longer (`values::clamped_int`)
        let clamped = case["whole_number"].get("value").map(|want| {
            let past = if want.as_f64().is_some_and(|n| n < 0.0) {
                i64::MIN
            } else {
                i64::MAX
            };
            json!({"value": want.as_i64().unwrap_or(past)})
        });
        let outcome = clamped.unwrap_or_else(|| case["whole_number"].clone());
        same(case, &outcome, whole_number(Some(&value)), |n| json!(n));
        let float = python_float_of(&value);
        same(case, &case["float"], float, |f| json!(float_repr(*f)));
    }
}

#[test]
fn golden_starts_a_clock_change_skips() {
    // Python kept the wall time as written on the fresh event, and its repository read it back an hour later: the
    // port reads it as Python's own instant on the store's clock from the start (see `parser::starts_at`)
    let golden = golden(EVENT_LIST);
    let base = json!({"id": 1, "organizer_id": 2, "organizer_name": "Store"});
    for case in cases(&golden, "gap_starts") {
        let mut raw = base.clone();
        raw["timezone"] = case["zone"].clone();
        raw["start_datetime"] = case["wall"].clone();
        let event = parse_event(&raw).expect("readable").expect("an event");
        let shown = event_json(&event);
        assert_eq!(shown["starts_at"]["utc_us"], case["utc_us"], "{case}");
        assert_eq!(shown["starts_at"]["wall"], case["stored_wall"], "{case}");
        assert_eq!(shown["starts_at"]["zone"], case["zone"], "{case}");
    }
}
