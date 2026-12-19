/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 16:19:35.068229
+ Revised: 	2026/12/15 19:09:10.804294
*/

//! The numbers only Python's `json.loads` reads (`NaN`, the infinities, a float past the largest, an integer of any
//! length) and strings that only look like them: `goldens/json_numbers.json` holds what the Python app read from
//! answers carrying them, field by field; and the starts a change to summer time skips (`goldens/event_list.json`).

use super::goldens::{cases, details_json, event_json, golden};
use crate::json::{MARK, Special, as_text, read_json, special};
use crate::page::{parse_event_details, parse_format_names};
use crate::parser::{parse_event, parse_event_list};
use crate::python_text::{python_repr, python_str, type_name};
use crate::values::{python_float_of, whole_number};
use bounty_board_settings::python_json::python_float;
use proptest::prelude::*;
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
        same(case, &case["float"], float, |f| json!(repr(*f)));
    }
}

/// Python's `repr` of a float.
fn repr(number: f64) -> String {
    match python_float(number).as_str() {
        "NaN" => "nan".to_owned(),
        "Infinity" => "inf".to_owned(),
        "-Infinity" => "-inf".to_owned(),
        finite => finite.to_owned(),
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

#[test]
fn unit_marked_numbers_read_as_numbers() {
    let value = read_json(r#"[NaN, Infinity, -Infinity, 1e400, -1e400, 1e-400, 7, -7, 18446744073709551615, 18446744073709551616, -9223372036854775809, "NaN", "x\"NaN"]"#)
        .expect("Python's JSON");
    let items = value.as_array().expect("a list");
    let specials: Vec<Option<String>> =
        items.iter().map(|v| special(v).map(|s| s.repr())).collect();
    let want = [
        Some("nan"),
        Some("inf"),
        Some("-inf"),
        Some("inf"),
        Some("-inf"),
        None,
        None,
        None,
        None,
        Some("18446744073709551616"),
        Some("-9223372036854775809"),
        None,
        None,
    ];
    assert_eq!(specials, want.map(|w| w.map(str::to_owned)));
    assert_eq!(items[5], json!(0.0));
    assert_eq!(items[8], json!(u64::MAX));
    assert_eq!(as_text(&items[11]), Some("NaN"));
    assert_eq!(as_text(&items[12]), Some("x\"NaN"));
    assert_eq!(as_text(&items[0]), None);
    assert_eq!(as_text(&items[6]), None);
    assert_eq!(type_name(&items[0]), "'float'");
    assert_eq!(type_name(&items[9]), "'int'");
    assert_eq!(Special::Int("5").type_name(), "'int'");
}

#[test]
fn unit_text_that_only_looks_marked_stays_text() {
    for text in [
        format!("{MARK}"),
        format!("{MARK}5"),
        format!("{MARK}-"),
        format!("{MARK}x"),
        format!("{MARK}1.5"),
    ] {
        let value = Value::String(text.clone());
        assert_eq!(special(&value), None, "{text:?}");
        assert_eq!(python_str(&value), text);
    }
    assert_eq!(special(&json!(5)), None);
}

#[test]
fn unit_json_python_refuses_stays_refused() {
    for text in [
        "NaNa",
        "Inf",
        "-",
        "01",
        "1.",
        "1e",
        "[1, -]",
        "\"open",
        "nan",
        "{\"a\": Infinityx}",
        "- 1",
    ] {
        assert!(read_json(text).is_err(), "{text}");
    }
    for (text, want) in [
        ("1.5e3", json!(1500.0)),
        ("-0", json!(0)),
        ("[-0, -0.0]", json!([0, -0.0])),
        ("[1E+2]", json!([100.0])),
        ("\"\\\\\"", json!("\\")),
    ] {
        assert_eq!(read_json(text).expect("JSON"), want, "{text}");
    }
}

/// JSON text of any value, with the numbers only Python reads and strings of any characters.
fn any_json() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        Just("null".to_owned()),
        Just("NaN".to_owned()),
        Just("Infinity".to_owned()),
        Just("-Infinity".to_owned()),
        "-?[1-9][0-9]{0,40}",
        "-?[0-9]\\.[0-9]{1,5}[eE][-+]?[0-9]{1,4}",
        any::<String>().prop_map(|s| Value::String(s).to_string()),
    ];
    leaf.prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..4)
                .prop_map(|v| format!("[{}]", v.join(", "))),
            proptest::collection::vec((any::<String>(), inner), 0..4).prop_map(|v| {
                let items: Vec<String> = v
                    .into_iter()
                    .map(|(k, v)| format!("{}: {v}", Value::String(k)))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }),
        ]
    })
}

proptest! {
    #[test]
    fn property_python_json_always_reads(text in any_json()) {
        let value = read_json(&text);
        prop_assert!(value.is_ok(), "{text}: {value:?}");
    }

    #[test]
    fn property_strings_read_back_unchanged(raw in any::<String>()) {
        let value = read_json(&Value::String(raw.clone()).to_string()).expect("a string");
        prop_assert_eq!(value, Value::String(raw));
    }
}
