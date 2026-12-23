/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:33:10.221274
+ Revised: 	2026/12/23 04:18:08.679233
*/

//! The golden of the extremes (`extremes.json` from `scripts/goldens/a3.py` at tag `v1.0.0`): numbers past a 64-bit
//! integer and instants past jiff's last one, which Python reads exactly. Each case holds the port to Python's value as
//! the port reads it: a quantity as the nearest `i64`, an instant as [`LAST_INSTANT`], and an identifier past an `i64`
//! as an unreadable event or page.

use crate::page::{parse_event_details, parse_format_names};
use crate::parser::{parse_event, parse_event_list};
use crate::values::{LAST_INSTANT, clamped_int, moment, whole_number};
use bounty_board_core::python::numbers::parse_whole;
use bounty_board_stores::{StoreEvent, StoreEventDetails};
use jiff::Timestamp;
use serde_json::{Map, Value, json};

const EXTREMES: &str = include_str!("../../goldens/extremes.json");

fn golden() -> Value {
    serde_json::from_str(EXTREMES).expect("a golden is JSON")
}

fn cases<'a>(golden: &'a Value, name: &str) -> &'a [Value] {
    let cases = golden[name]
        .as_array()
        .unwrap_or_else(|| panic!("no {name}"));
    assert!(cases.len() >= 6, "too few cases: {name}");
    cases
}

/// The fields read as instants (microseconds since 1970 in the golden).
const INSTANTS: [&str; 5] = [
    "start_datetime",
    "apply_start_datetime",
    "apply_end_datetime",
    "event_created_at",
    "updated_at",
];
/// The identifiers: past an `i64`, the event (or page) is unreadable.
const IDS: [&str; 2] = ["id", "organizer_id"];

/// A whole number Python read, as the port holds it: the nearest `i64`.
fn nearest(python: &Value) -> Value {
    match python {
        Value::Number(number) if number.as_i64().is_none() => {
            let below_zero = number.as_f64().is_some_and(|n| n < 0.0);
            json!(if below_zero { i64::MIN } else { i64::MAX })
        }
        other => other.clone(),
    }
}

/// An instant Python read (microseconds), as the port holds it: no later than [`LAST_INSTANT`].
fn held_instant(python: &Value) -> Value {
    match python {
        Value::Array(items) => Value::Array(items.iter().map(held_instant).collect()),
        Value::Number(micros) => {
            let micros = micros.as_i64().expect("microseconds");
            json!(micros.min(LAST_INSTANT.as_microsecond()))
        }
        other => other.clone(),
    }
}

/// Format names Python wrote (`format <id>`), with each ID as the port holds it: the nearest `i64`, so IDs past
/// one merge.
fn held_formats(python: &Value) -> Value {
    let names = python.as_array().expect("format names");
    let held = names.iter().map(|name| {
        let id = name.as_str().and_then(|name| name.strip_prefix("format "));
        let id = id.and_then(parse_whole).expect("a format id");
        json!(format!("format {}", id.nearest()))
    });
    Value::Array(held.collect())
}

/// What the port must read for `field` where Python read `python`; `None` when the port can't read it.
fn expected(field: &str, python: &Value) -> Option<Value> {
    if IDS.contains(&field) {
        return python.as_i64().map(|id| json!(id));
    }
    if field == "game_format_ids" {
        return Some(held_formats(python));
    }
    Some(if INSTANTS.contains(&field) {
        held_instant(python)
    } else {
        nearest(python)
    })
}

fn micros(moment: Option<Timestamp>) -> Value {
    moment.map_or(Value::Null, |m| json!(m.as_microsecond()))
}

fn event_field(event: &StoreEvent, field: &str) -> Value {
    match field {
        "id" => json!(event.id),
        "organizer_id" => json!(event.store_id),
        "max_join_count" => json!(event.capacity),
        "start_datetime" => micros(Some(event.starts_at.timestamp())),
        "apply_start_datetime" => micros(event.registration_opens_at),
        "event_created_at" => micros(event.listed_at),
        other => panic!("no event field {other}"),
    }
}

fn page_field(page: &StoreEventDetails, field: &str) -> Value {
    match field {
        "id" => json!(page.event_id),
        "status_id" => json!(page.status.as_str()),
        "max_join_count" => json!(page.capacity),
        "team_count" => json!(page.team_size),
        "count_applicants" => json!(page.applicants),
        "apply_start_datetime" => micros(page.registration_opens_at),
        "apply_end_datetime" => micros(page.registration_closes_at),
        "game_format_ids" => json!(page.formats),
        "updated_at" => json!(
            page.changes
                .iter()
                .map(|c| c.at.as_microsecond())
                .collect::<Vec<_>>()
        ),
        other => panic!("no page field {other}"),
    }
}

/// `case`'s field, what Python read and what the port must read.
fn case_parts(case: &Value) -> (&str, &Value, Option<Value>) {
    let field = case["field"].as_str().expect("a field");
    let python = case
        .get("value")
        .unwrap_or_else(|| panic!("Python read it: {case}"));
    (field, python, expected(field, python))
}

#[test]
fn golden_extremes_in_an_event_of_the_list() {
    let golden = golden();
    let base = golden["base"].as_object().expect("the base event");
    for case in cases(&golden, "events") {
        let (field, _, want) = case_parts(case);
        let mut raw = base.clone();
        raw.insert(field.to_owned(), case["input"].clone());
        let parsed = parse_event(&Value::Object(raw));
        match (want, parsed) {
            (Some(want), Ok(Some(event))) => assert_eq!(event_field(&event, field), want, "{case}"),
            (None, Err(why)) => assert!(why.to_string().starts_with("OverflowError"), "{why}"),
            (want, got) => panic!("{case}: wanted {want:?}, read {got:?}"),
        }
    }
}

fn format_names(ids: &[i64]) -> Vec<String> {
    ids.iter().map(|id| format!("format {id}")).collect()
}

#[test]
fn golden_extremes_in_an_event_page() {
    let golden = golden();
    for case in cases(&golden, "pages") {
        let (field, _, want) = case_parts(case);
        let body: &Map<String, Value> = case["body"].as_object().expect("a body");
        let parsed = parse_event_details(body, &mut format_names);
        match (want, parsed) {
            (Some(want), Ok(page)) => assert_eq!(page_field(&page, field), want, "{case}"),
            (None, Err(why)) => assert!(why.to_string().contains("OverflowError"), "{why}"),
            (want, got) => panic!("{case}: wanted {want:?}, read {got:?}"),
        }
    }
}

#[test]
fn golden_extremes_as_numbers_times_and_totals() {
    let golden = golden();
    for case in cases(&golden, "whole_numbers") {
        let want = nearest(&case["value"]);
        assert_eq!(
            json!(whole_number(Some(&case["input"])).expect("a number")),
            want,
            "{case}"
        );
        assert_eq!(
            clamped_int(&case["input"]).map(|n| json!(n)),
            Ok(want),
            "{case}"
        );
    }
    for case in cases(&golden, "moments") {
        let got = moment(Some(&case["input"])).expect("a time");
        assert_eq!(micros(got), held_instant(&case["value"]), "{case}");
    }
    for case in cases(&golden, "totals") {
        let payload = json!({"success": {"event_list": [], "total": case["input"]}});
        let (_, total) = parse_event_list(&payload).expect("a list");
        assert_eq!(json!(total), nearest(&case["value"]), "{case}");
    }
}

#[test]
fn golden_extremes_as_master_data_format_ids() {
    let golden = golden();
    for case in cases(&golden, "masters") {
        let master = json!({"game_format": {"1": {"id": case["input"], "format_name": "A"}}});
        let names = parse_format_names(master.as_object().expect("master data")).expect("formats");
        let names: Vec<(i64, String)> = names.into_iter().collect();
        let want = &case["value"][0];
        assert_eq!(
            json!(names),
            json!([[nearest(&want[0]), want[1]]]),
            "{case}"
        );
    }
}
