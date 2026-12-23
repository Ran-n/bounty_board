/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.275731
+ Revised: 	2026/12/23 04:18:08.281893
*/

//! Ported from `tests/domain/test_licence.py`: the times the clock showed, how a clock set back is noticed, and
//! the saved state, held to the file the Python app checked in (through `goldens/licence_state.json`).

use crate::state::LicenceState;
use crate::state_json::WrittenForms;
use crate::status::Refusal;
use jiff::{SignedDuration, Timestamp};
use serde_json::Value;
use std::sync::LazyLock;

/// 2026-11-11 12:00 UTC.
fn at() -> Timestamp {
    "2026-11-11T12:00:00Z".parse().expect("a moment")
}

fn later(seconds: i64) -> Timestamp {
    at() + SignedDuration::from_secs(seconds)
}

#[test]
fn test_the_latest_time_seen_only_moves_forward() {
    let mut state = LicenceState::default();
    state.saw(at());
    state.saw(at() - SignedDuration::from_mins(5));
    assert_eq!(state.latest_seen, Some(at()));
}

#[test]
fn test_small_steps_back_add_up() {
    let mut state = LicenceState::default();
    for seconds in [10_000, 9_000, 9_500, 8_800] {
        state.saw(later(seconds));
    }
    assert_eq!(state.rewound_seconds, 1_000 + 700);
    assert_eq!(state.rewound_by(later(8_000)), 1_700 + 800);
    assert_eq!(
        state.rewound_by(later(9_000)),
        1_700,
        "moving forward adds nothing"
    );
}

#[test]
fn test_a_clock_counts_as_set_back_past_an_hour_at_once_or_in_steps() {
    let mut state = LicenceState::default();
    state.saw(at());
    assert!(!state.clock_set_back(at() - SignedDuration::from_mins(59)));
    assert!(state.clock_set_back(at() - SignedDuration::from_mins(61)));
    for _ in 0..3 {
        // three steps of 25 minutes, each forward again in between
        state.saw(at());
        state.saw(at() - SignedDuration::from_mins(25));
    }
    assert!(state.clock_set_back(at()));
}

#[test]
fn test_server_time_adds_the_measured_offset_and_ignores_a_damaged_one() {
    let mut state = LicenceState {
        clock_offset_seconds: 120,
        ..LicenceState::default()
    };
    assert_eq!(state.server_now(at()), at() + SignedDuration::from_mins(2));
    state.clock_offset_seconds = 10_i64.pow(15);
    assert_eq!(state.server_now(at()), at());
}

#[test]
fn regression_server_time_outside_pythons_years_counts_as_none() {
    // Python's `now + timedelta(…)` overflows before year 1 and past 9999 and judges by `now`; the port took
    // jiff's wider range and judged by a time BCE, where no token has expired (fixed 2026-12-15).
    let first: Timestamp = "0001-01-01T00:00:00Z".parse().expect("a moment");
    let to_first = first.as_second() - at().as_second();
    let mut state = LicenceState {
        clock_offset_seconds: to_first,
        ..LicenceState::default()
    };
    assert_eq!(state.server_now(at()), first, "year 1 is Python's too");
    state.clock_offset_seconds = to_first - 1;
    assert_eq!(state.server_now(at()), at(), "a second before year 1");
    state.clock_offset_seconds = -100_000_000_000;
    assert_eq!(state.server_now(at()), at(), "about 1200 BCE");
    // 9999-12-31T23:59:59Z, Python's last second, is past jiff's last moment
    state.clock_offset_seconds = 253_402_300_799 - at().as_second();
    assert_eq!(
        state.server_now(at()),
        Timestamp::MAX,
        "held at jiff's last moment"
    );
    state.clock_offset_seconds += 1;
    assert_eq!(state.server_now(at()), at(), "past year 9999");
    state.clock_offset_seconds = Timestamp::MAX.as_second() - at().as_second();
    assert_eq!(
        state.server_now(at()).as_second(),
        Timestamp::MAX.as_second()
    );
}

#[test]
fn test_accepting_the_clock_makes_now_the_baseline() {
    let mut state = LicenceState {
        rewound_seconds: 5000,
        latest_seen: Some(at() + SignedDuration::from_hours(72)),
        ..LicenceState::default()
    };
    state.accept_clock(at(), at().as_second() + 30);
    assert_eq!(
        (
            state.latest_seen,
            state.last_seen,
            state.last_check,
            state.rewound_seconds
        ),
        (Some(at()), Some(at()), Some(at()), 0)
    );
    assert_eq!(state.clock_offset_seconds, 30);
}

#[test]
fn test_the_state_round_trips_through_json() {
    let state = LicenceState {
        device_key: Some("k".to_owned()),
        activation: Some("a".to_owned()),
        token: Some("t".to_owned()),
        latest_seen: Some(at()),
        last_seen: Some(at()),
        rewound_seconds: 3,
        clock_offset_seconds: -4,
        last_check: Some(at()),
        refusal: Some(Refusal::Expired),
        refusal_at: Some(at()),
        written: WrittenForms::default(),
    };
    assert_eq!(LicenceState::from_json(&state.to_json()), Ok(state));
}

#[test]
fn test_a_state_saved_with_fewer_fields_still_loads() {
    let expected = LicenceState {
        activation: Some("a".to_owned()),
        ..LicenceState::default()
    };
    assert_eq!(
        LicenceState::from_json(br#"{"activation": "a"}"#),
        Ok(expected)
    );
}

#[test]
fn test_a_damaged_state_is_an_error() {
    let damaged: [&[u8]; 6] = [
        b"",
        b"[]",
        b"null",
        br#"{"refusal": "gone"}"#,
        br#"{"latest_seen": "yesterday"}"#,
        br#"{"rewound_seconds": "3"}"#,
    ];
    for raw in damaged {
        let error = LicenceState::from_json(raw).expect_err("damaged");
        assert!(
            error.to_string().starts_with("not a saved licence state"),
            "{error}"
        );
    }
}

#[test]
fn test_the_state_never_shows_its_secrets() {
    let state = LicenceState {
        device_key: Some("secret-key".to_owned()),
        token: Some("tok-hid".to_owned()),
        activation: Some("a".to_owned()),
        ..LicenceState::default()
    };
    let shown = format!("{state:?}");
    assert!(
        !shown.contains("secret-key") && !shown.contains("tok-hid"),
        "{shown}"
    );
    assert!(
        shown.contains("\"a\"") && shown.contains("<redacted>"),
        "{shown}"
    );
    let none = format!("{:?}", LicenceState::default());
    assert!(!none.contains("<redacted>"), "nothing to hide: {none}");
}

#[test]
fn test_a_copy_is_independent() {
    let state = LicenceState {
        activation: Some("a".to_owned()),
        ..LicenceState::default()
    };
    let mut copied = state.clone();
    copied.activation = Some("b".to_owned());
    assert_eq!(state.activation.as_deref(), Some("a"));
}

static GOLDEN: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../goldens/licence_state.json"))
        .unwrap_or_else(|error| panic!("the licence state golden isn't JSON: {error}"))
});

/// The file the Python app checked in (`tests/domain/golden/licence_state.json`, on branch `python`).
fn saved() -> &'static str {
    GOLDEN["saved"]
        .as_str()
        .expect("the checked-in licence file")
}

/// A fixed state with every field set, built by hand: no real key, activation or token.
fn golden_state() -> LicenceState {
    let at: Timestamp = "2026-11-14T12:00:00Z".parse().expect("a moment");
    LicenceState {
        device_key: Some("c2VlZC1mb3ItYS1nb2xkZW4tZmlsZS1vbmx5LTMyYg".to_owned()),
        activation: Some("act_golden".to_owned()),
        token: Some("header.claims.signature".to_owned()),
        latest_seen: Some(at),
        last_seen: Some(at - SignedDuration::from_mins(5)),
        rewound_seconds: 300,
        clock_offset_seconds: -42,
        last_check: Some(at - SignedDuration::from_hours(3)),
        refusal: Some(Refusal::Expired),
        refusal_at: Some(at - SignedDuration::from_hours(24)),
        written: WrittenForms::default(),
    }
}

#[test]
fn golden_the_saved_licence_is_the_checked_in_one() {
    // The licence file outlives every update: its shape must not change unnoticed.
    assert_eq!(
        String::from_utf8(golden_state().to_json()).as_deref(),
        Ok(saved())
    );
}

#[test]
fn golden_the_checked_in_licence_still_reads() {
    assert_eq!(
        LicenceState::from_json(saved().as_bytes()),
        Ok(golden_state())
    );
}

#[test]
fn golden_saved_texts_load_as_the_python_app_loads_them() {
    let loaded = GOLDEN["loaded"].as_array().expect("the saved texts");
    for case in loaded {
        let raw = super::goldens::unhex(case[0].as_str().expect("a saved text, hex"));
        let written = LicenceState::from_json(&raw)
            .ok()
            .map(|state| String::from_utf8(state.to_json()).expect("ASCII"));
        let shown = String::from_utf8_lossy(&raw);
        assert_eq!(written.as_deref(), case[1].as_str(), "{shown}");
    }
}

#[test]
fn unit_times_are_written_with_microseconds_only_when_there_are_some() {
    let state = LicenceState {
        latest_seen: Some(at() + SignedDuration::from_nanos(1_500)),
        last_seen: Some(at() + SignedDuration::from_nanos(999)),
        ..LicenceState::default()
    };
    let text = String::from_utf8(state.to_json()).expect("ASCII");
    assert!(
        text.contains(r#""latest_seen":"2026-11-11T12:00:00.000001+00:00""#),
        "{text}"
    );
    assert!(
        text.contains(r#""last_seen":"2026-11-11T12:00:00+00:00""#),
        "{text}"
    );
}

#[test]
fn unit_control_characters_are_escaped_as_python_does() {
    let state = LicenceState {
        token: Some("\u{8}\u{c}\r\t\\\u{1}\u{7f}".to_owned()),
        ..LicenceState::default()
    };
    let text = String::from_utf8(state.to_json()).expect("ASCII");
    assert!(
        text.contains(r#""token":"\b\f\r\t\\\u0001\u007f""#),
        "{text}"
    );
    assert_eq!(LicenceState::from_json(text.as_bytes()), Ok(state));
}

#[test]
fn unit_a_field_of_the_wrong_kind_is_damage() {
    for raw in [
        &br#"{"refusal": 1}"#[..],
        br#"{"last_check": 5}"#,
        br#"{"rewound_seconds": 1.0}"#,
        br#"{"latest_seen": "2026-11-14T12:00:00z"}"#,
    ] {
        assert!(
            LicenceState::from_json(raw).is_err(),
            "{}",
            String::from_utf8_lossy(raw)
        );
    }
}

/// The saved field `name` of `state`, as written.
fn saved_field(state: &LicenceState, name: &str) -> String {
    let text = String::from_utf8(state.to_json()).expect("ASCII");
    let start = text.find(&format!("\"{name}\":")).expect("the field") + name.len() + 3;
    let end = text[start..]
        .find(",\"")
        .map_or(text.len() - 1, |end| start + end);
    text[start..end].to_owned()
}

#[test]
fn unit_a_text_field_of_another_kind_loads_and_is_saved_back_as_it_was() {
    // Python keeps any JSON value in a text field: `{"activation": 5}` is an activation, written back as 5.
    let mut state = LicenceState::from_json(br#"{"activation": 5, "device_key": "k"}"#)
        .expect("Python loads it");
    assert_eq!(state.activation.as_deref(), Some("5"));
    assert_eq!(state.device_key.as_deref(), Some("k"));
    assert_eq!(saved_field(&state, "activation"), "5");
    state.activation = Some("a".to_owned());
    assert_eq!(saved_field(&state, "activation"), "\"a\"");
    let state = LicenceState::from_json(br#"{"token": [true, null, {"b": 1.50}]}"#).expect("loads");
    assert_eq!(state.token.as_deref(), Some("[True, None, {'b': 1.5}]"));
    assert_eq!(saved_field(&state, "token"), r#"[true,null,{"b":1.5}]"#);
    let state = LicenceState::from_json(br#"{"device_key": false}"#).expect("loads");
    assert_eq!(state.device_key.as_deref(), Some("False"));
    assert_eq!(saved_field(&state, "device_key"), "false");
}

#[test]
fn unit_a_time_with_another_offset_or_none_is_saved_back_as_it_was() {
    let state = LicenceState::from_json(
        br#"{"latest_seen": "2026-11-14T14:00:00+02:00", "last_check": "2026-11-14 12:00"}"#,
    )
    .expect("Python loads it");
    let noon: Timestamp = "2026-11-14T12:00:00Z".parse().expect("a moment");
    assert_eq!(state.latest_seen, Some(noon));
    assert_eq!(
        state.last_check,
        Some(noon),
        "a time without an offset is UTC"
    );
    assert_eq!(
        saved_field(&state, "latest_seen"),
        r#""2026-11-14T14:00:00+02:00""#
    );
    assert_eq!(
        saved_field(&state, "last_check"),
        r#""2026-11-14T12:00:00""#
    );
    let mut moved = state.clone();
    moved.saw(noon + SignedDuration::from_secs(1));
    assert_eq!(
        saved_field(&moved, "latest_seen"),
        r#""2026-11-14T12:00:01+00:00""#
    );
    assert_eq!(
        saved_field(&moved, "last_check"),
        r#""2026-11-14T12:00:00""#
    );
}

#[test]
fn unit_a_whole_number_past_64_bits_is_held_at_the_nearest_and_saved_back() {
    let state = LicenceState::from_json(
        br#"{"rewound_seconds": 100000000000000000000000, "clock_offset_seconds": -100000000000000000000000}"#,
    )
    .expect("Python loads it");
    assert_eq!(state.rewound_seconds, i64::MAX);
    assert_eq!(state.clock_offset_seconds, i64::MIN);
    assert!(
        state.clock_set_back(at()),
        "a clock set back that far stays set back"
    );
    assert_eq!(
        saved_field(&state, "rewound_seconds"),
        "100000000000000000000000"
    );
    let mut checked = state.clone();
    checked.accept_clock(at(), at().as_second());
    assert_eq!(saved_field(&checked, "rewound_seconds"), "0");
    assert_eq!(saved_field(&checked, "clock_offset_seconds"), "0");
}

#[test]
fn unit_written_forms_are_not_part_of_the_state_and_are_never_shown() {
    let loaded = LicenceState::from_json(br#"{"token": 12345}"#).expect("loads");
    let held = LicenceState {
        token: Some("12345".to_owned()),
        ..LicenceState::default()
    };
    assert_eq!(loaded, held);
    assert_eq!(format!("{:?}", loaded.written), r#"["token"]"#);
    assert!(!format!("{loaded:?}").contains("12345"), "{loaded:?}");
}
