/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.251597
+ Revised: 	2026/12/20 01:59:01.891083
*/

//! `tests/adapters/tcg_plus/test_details.py`, its parser cases: one event's page and the master data's format
//! names, on the saved answers and on made-up ones.

use super::fixture;
use crate::page::{parse_event_details, parse_format_names};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_stores::testing::utc;
use bounty_board_stores::{EventStatus, LoggedChange, StoreEventDetails};
use jiff::civil::DateTime;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

fn names(ids: &[i64]) -> Vec<String> {
    ids.iter().map(|id| format!("format {id}")).collect()
}

fn object(value: Value) -> Map<String, Value> {
    value.as_object().expect("an object").clone()
}

/// `{"event": {"id": 5, …event}}`.
fn body(event: Value) -> Map<String, Value> {
    let mut fields = object(json!({"id": 5}));
    fields.extend(object(event));
    object(json!({ "event": fields }))
}

fn parse(body: &Map<String, Value>) -> Result<StoreEventDetails, SourceError> {
    parse_event_details(body, &mut names)
}

fn parsed(body: &Map<String, Value>) -> StoreEventDetails {
    parse(body).expect("a readable page")
}

#[test]
fn test_reads_a_real_event_page() {
    let page = fixture("tcg_plus_event.json");
    let d = parsed(page["success"].as_object().expect("success"));
    assert_eq!(d.event_id, 101);
    assert_eq!(d.status, EventStatus::Accepting);
    assert_eq!(
        (d.applicants, d.capacity, d.full, d.lottery),
        (7, Some(16), false, false)
    );
    assert_eq!(d.places_left(), Some(9));
    assert_eq!(
        d.registration_opens_at,
        Some(utc(DateTime::constant(2026, 8, 17, 19, 0, 0, 0)))
    );
    assert_eq!(
        d.registration_closes_at,
        Some(utc(DateTime::constant(2026, 10, 19, 15, 0, 0, 0)))
    );
    assert_eq!(d.formats, ["format 226"]);
    assert_eq!(d.team_size, 1);
    assert!(
        d.conditions
            .starts_with("Themed Battle format (Players can only use 'Four Emperors'")
    );
    assert_eq!(d.notes, "Doors open at 17:00.\n\nBring sleeves.");
    assert!(
        d.description
            .starts_with("For more information, please refer to the official website.\n")
    );
    assert_eq!(d.phone, "986 000 000");
    assert_eq!(d.banner_url, "https://files.test/banner.png");
    assert!(!d.identity_check && !d.at_store_only);
    assert_eq!(d.changes, real_page_changes());
    assert!(d.read_at.is_none());
}

/// The change log of `tcg_plus_event.json`, in order.
fn real_page_changes() -> Vec<LoggedChange> {
    let at = utc(DateTime::constant(2026, 9, 30, 15, 35, 53, 0));
    let change = |field: &str, old: &str, new: &str| LoggedChange {
        at,
        field: field.to_owned(),
        old: old.to_owned(),
        new: new.to_owned(),
    };
    vec![
        change("starts_at", "2026/10/24 10:30:00", "2026/10/21 18:30:00"),
        change("place name", "Old hall", "New hall"),
    ]
}

#[test]
fn test_reads_format_names_from_the_master_data() {
    let master = fixture("tcg_plus_masterdata.json");
    let names = parse_format_names(master["success"].as_object().expect("success")).expect("names");
    assert_eq!(names[&226], "Constructed : Standard Regulation");
    assert_eq!(names[&10], "Deck Limited");
}

#[test]
fn test_master_data_without_formats_is_a_layout_error() {
    for bad in [json!({}), json!({"game_format": []})] {
        let error = parse_format_names(&object(bad)).expect_err("no formats");
        assert!(
            matches!(&error, SourceError::Layout(why) if why.contains("no game formats")),
            "{error:?}"
        );
    }
}

#[test]
fn test_master_data_skips_formats_without_an_id_or_name() {
    let raw = json!({"game_format": {"1": {"id": 1, "format_name": "A"}, "2": {"format_name": "B"}, "3": {"id": 3}, "4": "x"}});
    let names = parse_format_names(&object(raw)).expect("names");
    assert_eq!(names, HashMap::from([(1, "A".to_owned())]));
}

#[test]
fn test_status_ids() {
    let cases = [
        (json!({"status_id": 11}), EventStatus::Accepting),
        (json!({"status_id": "21"}), EventStatus::Closed),
        (json!({"status_id": 31}), EventStatus::Drawn),
        (json!({"status_id": 51}), EventStatus::Running),
        (json!({"status_id": 61}), EventStatus::Finished),
        (json!({"status_id": 99}), EventStatus::Unknown),
        (json!({}), EventStatus::Unknown),
    ];
    for (event, status) in cases {
        assert_eq!(parsed(&body(event.clone())).status, status, "{event}");
    }
}

#[test]
fn test_hidden_capacity_and_lottery() {
    let event = json!({"max_join_count": 16, "is_capacity_hidden": true, "is_arriving_first": false, "is_over_max_join_count": true});
    let d = parsed(&body(event));
    assert!(d.capacity.is_none() && d.lottery && d.full);
    assert!(d.places_left().is_none());
}

#[test]
fn test_teams_identity_checks_and_store_only_entry() {
    let d = parsed(&body(
        json!({"team_count": "3", "is_mynumber_auth_checkin": true, "no_use_tcg_plus": true}),
    ));
    assert!(d.team_size == 3 && d.identity_check && d.at_store_only);
}

#[test]
fn test_each_identity_flag_counts() {
    let flags = [
        "is_mynumber_auth_entry",
        "is_mynumber_auth_checkin",
        "event_application_face_recognition_setting",
        "checkin_face_recognition_setting",
    ];
    for flag in flags {
        assert!(parsed(&body(json!({ flag: 1 }))).identity_check, "{flag}");
    }
}

#[test]
fn test_bare_event_gets_defaults() {
    let d = parsed(&body(json!({})));
    assert_eq!((d.applicants, d.capacity, d.team_size), (0, None, 1));
    assert!(d.formats.is_empty() && d.changes.is_empty());
    assert!(
        [
            &d.notes,
            &d.conditions,
            &d.description,
            &d.phone,
            &d.banner_url
        ]
        .iter()
        .all(|t| t.is_empty())
    );
}

#[test]
fn test_formats_skip_unreadable_ids() {
    let mut asked = Vec::new();
    let mut record = |ids: &[i64]| {
        asked.push(ids.to_vec());
        Vec::new()
    };
    parse_event_details(
        &body(json!({"game_format_ids": [226, "x", null, "227"]})),
        &mut record,
    )
    .expect("a page");
    assert_eq!(asked, [vec![226, 227]]);
}

#[test]
fn test_no_event_is_a_layout_error() {
    for answer in [json!({}), json!({"event": null}), json!({"event": []})] {
        let error = parse(&object(answer.clone())).expect_err("no event");
        assert!(
            matches!(&error, SourceError::Layout(why) if why.contains("no event")),
            "{answer}: {error:?}"
        );
    }
}

#[test]
fn test_unreadable_event_is_a_layout_error() {
    for event in [
        json!({"id": "x"}),
        json!({}),
        json!({"id": 5, "apply_start_datetime": "not a date"}),
    ] {
        let error = parse(&object(json!({ "event": event }))).expect_err("unreadable");
        let unreadable =
            matches!(&error, SourceError::Layout(why) if why.contains("unreadable event"));
        assert!(unreadable, "{event}: {error:?}");
    }
}

fn with_log(log: Value) -> Map<String, Value> {
    let mut answer = body(json!({}));
    answer.insert("event_change_log".to_owned(), log);
    answer
}

#[test]
fn test_change_log_known_and_unknown_items_oldest_first() {
    let log = json!([
        {"updated_at": "2026-10-02T10:00:00+00:00", "value": [{"item_name": "maxJoinCount", "old_value": 16}]},
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"item_name": "applyEndDatetime", "new_value": "x"}]},
        {"updated_at": "2026-10-03T10:00:00+00:00", "value": [{"item_name": "event_title", "old_value": "a"}]},
    ]);
    let changes = parsed(&with_log(log)).changes;
    let read: Vec<(&str, &str, &str)> = changes
        .iter()
        .map(|c| (c.field.as_str(), c.old.as_str(), c.new.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            ("registration_closes_at", "", "x"),
            ("capacity", "16", ""),
            ("event title", "a", "")
        ]
    );
}

#[test]
fn test_unreadable_change_log_entry_is_skipped_with_a_warning() {
    let log = json!([
        {"value": []},
        {"updated_at": "bad", "value": []},
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"old_value": "no name"}]},
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"item_name": "endDate", "new_value": "2026-10-21"}]},
    ]);
    let (d, logs) = logs_at(tracing::Level::WARN, || parsed(&with_log(log)));
    assert_eq!(
        d.changes
            .iter()
            .map(|c| c.field.as_str())
            .collect::<Vec<_>>(),
        ["end_date"]
    );
    assert_eq!(
        logs.matches("unreadable TCG+ change log entry").count(),
        3,
        "{logs}"
    );
}

#[test]
fn regression_an_unreadable_change_log_entry_is_named_in_pythons_words() {
    let dated = |value: serde_json::Value| json!({"updated_at": "2026-10-01T10:00:00+00:00", "value": value});
    for (entry, why) in [
        (json!("x"), "string indices must be integers, not 'str'"),
        (
            json!([]),
            "list indices must be integers or slices, not str",
        ),
        (json!(5), "'int' object is not subscriptable"),
        (
            dated(json!("x")),
            "string indices must be integers, not 'str'",
        ),
        (
            dated(json!({"a": 1})),
            "string indices must be integers, not 'str'",
        ),
        (dated(json!(5)), "'int' object is not iterable"),
        (dated(json!([5])), "'int' object is not subscriptable"),
    ] {
        let (_, logs) = logs_at(tracing::Level::WARN, || parsed(&with_log(json!([entry]))));
        assert!(logs.contains(why), "{entry}: {logs}");
    }
}

#[test]
fn regression_change_log_entry_without_a_time_is_skipped() {
    // an entry with an empty updated_at became a change at None, and sorting it next to a dated one raised
    for stamp in [json!(null), json!("")] {
        let log = json!([
            {"updated_at": stamp, "value": [{"item_name": "maxJoinCount", "old_value": 16}]},
            {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"item_name": "endDate", "new_value": "2026-10-21"}]},
        ]);
        let (d, logs) = logs_at(tracing::Level::WARN, || parsed(&with_log(log)));
        assert_eq!(
            d.changes
                .iter()
                .map(|c| c.field.as_str())
                .collect::<Vec<_>>(),
            ["end_date"]
        );
        assert!(logs.contains("unreadable TCG+ change log entry"), "{logs}");
    }
}

#[test]
fn test_change_log_that_is_not_a_list_is_ignored() {
    assert!(parsed(&with_log(json!({"x": 1}))).changes.is_empty());
}
