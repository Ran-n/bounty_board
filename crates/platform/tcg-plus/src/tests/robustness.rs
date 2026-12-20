/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.320219
+ Revised: 	2026/12/20 01:12:13.845210
*/

//! `tests/adapters/tcg_plus/test_robustness.py`: TCG+ answers that aren't shaped as expected, and what the search
//! keeps out of its logs.

use super::search::{PATH, page, raw, search, tcg};
use crate::parser::{parse_event, parse_event_list};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::money::Money;
use bounty_board_core::python::json::read_json;
use bounty_board_http::testing::{Reply, Server};
use bounty_board_stores::StoreEventSource;
use proptest::prelude::*;
use serde_json::{Value, json};

fn listed(events: Vec<Value>) -> Value {
    let total = i64::try_from(events.len()).expect("a count");
    page(events, total)
}

fn warnings(logs: &str) -> Vec<&str> {
    logs.lines()
        .filter(|line| line.contains(" WARN "))
        .collect()
}

#[test]
fn regression_an_item_that_is_not_an_event_is_skipped_with_a_warning() {
    // `raw.get` on a null or string item raised AttributeError, which wasn't caught: one odd item lost the page
    let junk = [
        json!(null),
        json!("text"),
        json!(7),
        json!(1.5),
        json!(true),
        json!([1, 2]),
        json!([]),
        json!(["x"]),
    ];
    for item in junk {
        let payload = page(
            vec![raw(json!({"id": 1})), item.clone(), raw(json!({"id": 3}))],
            3,
        );
        let (parsed, logs) = logs_at(tracing::Level::WARN, || parse_event_list(&payload));
        let (events, total) = parsed.expect("a page");
        assert_eq!(
            events.iter().map(|e| e.id).collect::<Vec<_>>(),
            [1, 3],
            "{item}"
        );
        assert_eq!(total, 3);
        let warned = warnings(&logs);
        assert_eq!(warned.len(), 1, "{logs}");
        assert!(
            warned[0].contains("bounty_board::tcg_plus: skipped unreadable TCG+ event"),
            "{logs}"
        );
    }
}

#[test]
fn test_every_unreadable_item_gets_its_own_warning() {
    let payload = listed(vec![
        json!(null),
        json!("x"),
        json!({"id": "no"}),
        raw(json!({"id": 4})),
    ]);
    let (parsed, logs) = logs_at(tracing::Level::WARN, || parse_event_list(&payload));
    assert_eq!(
        parsed
            .expect("a page")
            .0
            .iter()
            .map(|e| e.id)
            .collect::<Vec<_>>(),
        [4]
    );
    // every record captured, at any level, as Python's `len(caplog.records)`: the three warnings and nothing else
    assert_eq!(logs.lines().count(), 3, "{logs}");
    assert_eq!(warnings(&logs).len(), 3, "{logs}");
}

#[test]
fn regression_a_fee_that_is_not_a_number_is_no_fee_not_a_lost_event() {
    // int(Decimal("Infinity")) raised OverflowError (and "NaN" ValueError), which skipped the whole event
    for fee in [
        "Infinity",
        "-Infinity",
        "NaN",
        "sNaN",
        "1e999999999",
        "inf",
        "abc",
        "1,5",
    ] {
        let event = parse_event(&raw(
            json!({"entryFee": fee, "entry_fee_currency_code": "EUR"}),
        ));
        let event = event.expect("readable").expect("an event");
        assert!(event.entry_fee.is_none(), "{fee}");
    }
}

#[test]
fn test_a_fee_is_read_in_minor_units() {
    for (fee, minor) in [
        (json!("7.000"), 700),
        (json!(7), 700),
        (json!("0"), 0),
        (json!("12.5"), 1250),
    ] {
        let event = parse_event(&raw(
            json!({"entryFee": fee, "entry_fee_currency_code": "eur"}),
        ));
        let event = event.expect("readable").expect("an event");
        assert_eq!(event.entry_fee, Some(Money::new(minor, "EUR")), "{fee}");
    }
}

/// Python's `st.integers()`: a whole number of any length, as Python's JSON reads it.
fn any_integer() -> impl Strategy<Value = Value> {
    "-?[1-9][0-9]{0,40}|0".prop_map(|digits| read_json(&digits).expect("a JSON number"))
}

/// Python's `st.floats()`: any float, NaN and the infinities included, as Python's JSON reads it.
fn any_float() -> impl Strategy<Value = Value> {
    any::<f64>().prop_map(|x| {
        let text = if x.is_nan() {
            "NaN".to_owned()
        } else if x.is_infinite() {
            (if x > 0.0 { "Infinity" } else { "-Infinity" }).to_owned()
        } else {
            json!(x).to_string()
        };
        read_json(&text).expect("a JSON number")
    })
}

/// Python's `st.text(max_size=…)`: any characters, line breaks included.
fn any_text(max: usize) -> impl Strategy<Value = Value> {
    proptest::string::string_regex(&format!("(?s).{{0,{max}}}"))
        .expect("a pattern")
        .prop_map(Value::from)
}

fn any_fee() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any_text(12),
        any_float(),
        any_integer(),
        proptest::collection::vec(any_integer(), 0..=2).prop_map(Value::Array),
    ]
}

fn any_item() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any_text(5),
        any_integer(),
        proptest::collection::btree_map(
            proptest::string::string_regex("(?s).{0,4}").expect("a pattern"),
            Just(Value::Null),
            0..=3
        )
        .prop_map(|m| json!(m)),
    ]
}

proptest! {
    #[test]
    fn regression_no_fee_value_makes_an_event_unreadable(fee in any_fee()) {
        let event = parse_event(&raw(json!({"entryFee": fee, "entry_fee_currency_code": "EUR"})));
        let event = event.expect("readable").expect("an event");
        prop_assert!(event.entry_fee.is_none_or(|fee| fee.amount_minor >= 0));
    }

    #[test]
    fn property_a_list_of_anything_never_raises(items in proptest::collection::vec(any_item(), 0..=6)) {
        let count = items.len();
        let (events, total) = parse_event_list(&listed(items)).expect("a page");
        prop_assert!(events.is_empty());
        prop_assert_eq!(total, i64::try_from(count).expect("a count"));
    }
}

#[test]
fn regression_a_failed_search_never_shows_the_home_position() {
    // the search URL carries current_lat/current_lng; the failure's log line and error quoted it all
    for status in [403, 404, 500] {
        let server = Server::start(move |_| Reply::new(status, ""));
        let (failed, logs) = logs_at(tracing::Level::DEBUG, || tcg(&server).search(&search(25)));
        let error = failed.expect_err("failed");
        assert!(
            matches!(error, SourceError::Unreachable(_) | SourceError::Missing(_)),
            "{error:?}"
        );
        let shown = format!("{error}{error:?}{logs}");
        assert!(
            !shown.contains("42.2406") && !shown.contains("-8.7207"),
            "{shown}"
        );
        assert!(!shown.contains("current_lat"), "{shown}");
    }
}

#[test]
fn test_a_successful_search_never_logs_the_home_position() {
    let server = Server::start(|_| Reply::new(200, listed(vec![raw(json!({}))]).to_string()));
    let (listing, logs) = logs_at(tracing::Level::DEBUG, || tcg(&server).search(&search(25)));
    assert_eq!(listing.expect("a listing").events.len(), 1);
    assert!(
        !logs.contains("42.2406") && !logs.contains("-8.7207"),
        "{logs}"
    );
    assert_eq!(server.count(PATH), 1);
}

#[test]
fn regression_an_odd_answer_reads_as_pythons_error() {
    // every shape error read "unexpected event list response: …", the list that wasn't one included
    let cases = [
        (
            r#"{"success": {"event_list": "x"}}"#,
            "TCG+ event search: event_list is not a list",
        ),
        (
            "{}",
            "TCG+ event search: unexpected event list response: KeyError('success')",
        ),
        (
            r#"{"success": {"event_list": [], "total": NaN}}"#,
            "TCG+ event search: unexpected event list response: ValueError('cannot convert float NaN to integer')",
        ),
    ];
    for (body, want) in cases {
        let server = Server::start(move |_| Reply::new(200, body));
        let error = tcg(&server).search(&search(25)).expect_err("unreadable");
        let SourceError::Layout(text) = error else {
            panic!("{body}: {error:?}");
        };
        assert_eq!(text, want, "{body}");
    }
}

#[test]
fn unit_an_event_without_an_id_is_warned_as_none() {
    // Python's `str(raw.get("id"))`
    let payload = listed(vec![json!({"timezone": "Europe/Madrid"})]);
    let (parsed, logs) = logs_at(tracing::Level::WARN, || parse_event_list(&payload));
    assert!(parsed.expect("a page").0.is_empty());
    assert!(
        logs.contains("skipped unreadable TCG+ event None: KeyError('id')"),
        "{logs}"
    );
}
