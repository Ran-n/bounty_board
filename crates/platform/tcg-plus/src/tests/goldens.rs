/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.089721
+ Revised: 	2026/12/23 04:18:08.709906
*/

//! The differential goldens of the read side (`scripts/goldens/a3.py` at tag `v1.0.0`): what the Python app's
//! parsers make of the saved TCG+ answers and of every generated variant (odd types, dates, amounts), case for case.
//! Instants are microseconds since 1970 in UTC.

use crate::fee::entry_fee;
use crate::page::{paragraphs, parse_event_details, parse_format_names};
use crate::parser::{parse_event, parse_event_list};
use crate::values::{clean_text, key_words};
use crate::values::{moment, whole_number};
use bounty_board_core::money::Money;
use bounty_board_stores::{StoreEvent, StoreEventDetails};
use jiff::Timestamp;
use serde_json::{Value, json};

const EVENT_LIST: &str = include_str!("../../goldens/event_list.json");
const VALUES: &str = include_str!("../../goldens/values.json");
const EVENT_PAGE: &str = include_str!("../../goldens/event_page.json");

pub(super) fn golden(text: &str) -> Value {
    serde_json::from_str(text).expect("a golden is JSON")
}

pub(super) fn cases<'a>(golden: &'a Value, name: &str) -> &'a [Value] {
    let cases = golden[name]
        .as_array()
        .unwrap_or_else(|| panic!("no {name}"));
    assert!(!cases.is_empty(), "a golden without cases: {name}");
    cases
}

fn micros(moment: Option<Timestamp>) -> Value {
    moment.map_or(Value::Null, |m| json!(m.as_microsecond()))
}

fn money(fee: Option<&Money>) -> Value {
    fee.map_or(Value::Null, |fee| json!([fee.amount_minor, fee.currency]))
}

/// Python's `isoformat()` of a naive date-time: microseconds only when there are some.
fn iso(wall: jiff::civil::DateTime) -> String {
    let base = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        wall.year(),
        wall.month(),
        wall.day(),
        wall.hour(),
        wall.minute(),
        wall.second()
    );
    match wall.subsec_nanosecond() / 1000 {
        0 => base,
        micros => format!("{base}.{micros:06}"),
    }
}

pub(super) fn event_json(event: &StoreEvent) -> Value {
    json!({
        "id": event.id,
        "store_id": event.store_id,
        "store_name": event.store_name,
        "series": event.series,
        "starts_at": {
            "wall": iso(event.starts_at.datetime()),
            "zone": event.starts_at.time_zone().iana_name(),
            "utc_us": event.starts_at.timestamp().as_microsecond(),
        },
        "address": event.address,
        "coordinates": event.coordinates.map(|c| json!([c.latitude, c.longitude])),
        "entry_fee": money(event.entry_fee.as_ref()),
        "capacity": event.capacity,
        "lottery": event.lottery,
        "registration_opens_at": micros(event.registration_opens_at),
        "cancelled": event.cancelled,
        "store_link": event.store_link,
        "listed_at": micros(event.listed_at),
        "link": event.link(),
        "kind": event.kind(),
    })
}

#[test]
fn golden_every_raw_event() {
    let golden = golden(EVENT_LIST);
    for case in cases(&golden, "events") {
        let parsed = parse_event(&case["raw"]);
        match (case.get("value"), parsed) {
            (Some(want), Ok(event)) => {
                let got = event.as_ref().map_or(Value::Null, event_json);
                assert_eq!(&got, want, "{}", case["raw"]);
            }
            (None, Err(_)) => {}
            (want, got) => panic!("{}: Python {want:?}, Rust {got:?}", case["raw"]),
        }
    }
}

#[test]
fn golden_every_event_list_answer() {
    let golden = golden(EVENT_LIST);
    for case in cases(&golden, "pages") {
        match (case.get("value"), parse_event_list(&case["payload"])) {
            (Some(want), Ok((events, total))) => {
                let events: Vec<Value> = events.iter().map(event_json).collect();
                assert_eq!(
                    json!({"events": events, "total": total}),
                    *want,
                    "{}",
                    case["payload"]
                );
            }
            (None, Err(_)) => {}
            (want, got) => panic!("{}: Python {want:?}, Rust {got:?}", case["payload"]),
        }
    }
}

#[test]
fn golden_moments() {
    let golden = golden(VALUES);
    for case in cases(&golden, "moments") {
        match (case.get("value"), moment(Some(&case["input"]))) {
            (Some(want), Ok(got)) => assert_eq!(micros(got), *want, "{}", case["input"]),
            (None, Err(_)) => {}
            (want, got) => panic!("{}: Python {want:?}, Rust {got:?}", case["input"]),
        }
    }
}

#[test]
fn golden_entry_fees() {
    let golden = golden(VALUES);
    for case in cases(&golden, "fees") {
        let got = entry_fee(Some(&case["amount"]), Some(&case["currency"]));
        let want = case
            .get("value")
            .unwrap_or_else(|| panic!("Python failed: {case}"));
        assert_eq!(money(got.as_ref()), *want, "{case}");
    }
}

#[test]
fn golden_text_helpers() {
    let golden = golden(VALUES);
    for case in cases(&golden, "clean_texts") {
        assert_eq!(
            clean_text(Some(&case["value"])),
            case["text"].as_str().expect("text"),
            "{case}"
        );
    }
    for case in cases(&golden, "whole_numbers") {
        assert_eq!(
            whole_number(Some(&case["value"])).expect("a number"),
            case["number"].as_i64().expect("number"),
            "{case}"
        );
    }
    for case in cases(&golden, "key_words") {
        let key = case["key"].as_str().expect("key");
        assert_eq!(
            key_words(key),
            case["words"].as_str().expect("words"),
            "{case}"
        );
    }
}

pub(super) fn details_json(d: &StoreEventDetails) -> Value {
    let changes: Vec<Value> = d
        .changes
        .iter()
        .map(|c| json!([c.at.as_microsecond(), c.field, c.old, c.new]))
        .collect();
    json!({
        "event_id": d.event_id,
        "status": d.status.as_str(),
        "applicants": d.applicants,
        "capacity": d.capacity,
        "full": d.full,
        "lottery": d.lottery,
        "registration_opens_at": micros(d.registration_opens_at),
        "registration_closes_at": micros(d.registration_closes_at),
        "formats": d.formats,
        "team_size": d.team_size,
        "conditions": d.conditions,
        "notes": d.notes,
        "description": d.description,
        "phone": d.phone,
        "banner_url": d.banner_url,
        "identity_check": d.identity_check,
        "at_store_only": d.at_store_only,
        "changes": changes,
        "places_left": d.places_left(),
    })
}

#[test]
fn golden_every_event_page() {
    let golden = golden(EVENT_PAGE);
    for case in cases(&golden, "pages") {
        let body = case["body"].as_object().expect("a body");
        let mut asked: Vec<Vec<i64>> = Vec::new();
        let parsed = parse_event_details(body, &mut |ids| {
            asked.push(ids.to_vec());
            ids.iter().map(|id| format!("format {id}")).collect()
        });
        match (case.get("value"), parsed) {
            (Some(want), Ok(details)) => {
                assert_eq!(details_json(&details), *want, "{}", case["body"])
            }
            (None, Err(_)) => {}
            (want, got) => panic!("{}: Python {want:?}, Rust {got:?}", case["body"]),
        }
        assert_eq!(json!(asked), case["asked"], "{}", case["body"]);
    }
}

#[test]
fn golden_master_data_and_paragraphs() {
    let golden = golden(EVENT_PAGE);
    for case in cases(&golden, "masters") {
        let master = case["master"].as_object().expect("master data");
        match (case.get("names"), parse_format_names(master)) {
            (Some(want), Ok(names)) => {
                let mut names: Vec<(i64, String)> = names.into_iter().collect();
                names.sort();
                assert_eq!(json!(names), *want, "{}", case["master"]);
            }
            (None, Err(_)) => {}
            (want, got) => panic!("{}: Python {want:?}, Rust {got:?}", case["master"]),
        }
    }
    for case in cases(&golden, "paragraphs") {
        assert_eq!(
            paragraphs(Some(&case["value"])),
            case["text"].as_str().expect("text"),
            "{case}"
        );
    }
}
