/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:37:53.390767
+ Revised: 	2026/12/20 01:12:09.027487
*/

//! Numbers and instants past what an `i64` and jiff hold (`values`): a quantity is read as the nearest `i64`, an
//! instant as [`LAST_INSTANT`], each with a warning, and an identifier is an `OverflowError` (the golden of the
//! extremes holds them to Python's values).

use crate::isoformat::from_iso_format;
use crate::page::parse_format_names;
use crate::parser::parse_event;
use crate::values::{LAST_INSTANT, clamped_int, moment};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::python::values::{Unreadable, python_int};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::json;

#[test]
fn unit_the_last_instant_is_jiffs_last_whole_second() {
    assert_eq!(LAST_INSTANT.as_second(), Timestamp::MAX.as_second());
    assert_eq!(LAST_INSTANT.subsec_nanosecond(), 0);
    assert_eq!(LAST_INSTANT.to_string(), "9999-12-30T22:00:00Z");
}

#[test]
fn unit_a_start_past_the_last_instant_is_read_as_it_on_the_stores_clock() {
    let raw = json!({"id": 1, "organizer_id": 2, "start_datetime": "9999-12-31T23:59:59", "timezone": "Asia/Tokyo"});
    let (event, logs) = logs_at(tracing::Level::WARN, || parse_event(&raw));
    let event = event.expect("readable").expect("not online");
    let tokyo = TimeZone::get("Asia/Tokyo").expect("the bundled zones");
    assert_eq!(event.starts_at, LAST_INSTANT.to_zoned_datetime(tokyo));
    assert!(
        logs.contains("TCG+ start 9999-12-31T23:59:59 on the store's clock")
            && logs.contains("read as 9999-12-30T22:00:00Z"),
        "{logs}"
    );
}

#[test]
fn unit_what_is_read_as_the_nearest_value_is_logged() {
    let (number, logs) = logs_at(tracing::Level::WARN, || clamped_int(&json!(1e30)));
    assert_eq!(number, Ok(i64::MAX));
    assert!(
        logs.contains("bounty_board::tcg_plus: TCG+ number 1e+30 is past a 64-bit integer; read as 9223372036854775807"),
        "{logs}"
    );
    let (time, logs) = logs_at(tracing::Level::WARN, || {
        moment(Some(&json!("9999-12-31T23:59:59")))
    });
    assert_eq!(time, Ok(Some(LAST_INSTANT)));
    assert!(
        logs.contains("TCG+ time '9999-12-31T23:59:59' is past the last instant this app knows"),
        "{logs}"
    );
    let (fits, logs) = logs_at(tracing::Level::WARN, || clamped_int(&json!("-12")));
    assert_eq!((fits, logs.as_str()), (Ok(-12), ""));
}

#[test]
fn unit_an_identifier_past_an_i64_is_an_overflow_and_a_quantity_is_not() {
    for big in [json!(u64::MAX), json!(1e300), json!("99999999999999999999")] {
        let error = python_int(&big).expect_err("past an i64");
        assert!(error.to_string().starts_with("OverflowError("), "{error}");
        assert_eq!(clamped_int(&big), Ok(i64::MAX), "{big}");
    }
    assert_eq!(clamped_int(&json!(-1e300)), Ok(i64::MIN));
    // -2^63 as a float is also serde_json's reading of -2^63 - 1: past an i64, read as its least
    let edge = json!(-9_223_372_036_854_775_808.0_f64);
    assert!(matches!(python_int(&edge), Err(Unreadable::Overflow(_))));
    assert_eq!(clamped_int(&edge), Ok(i64::MIN));
    assert_eq!(python_int(&json!(i64::MIN)), Ok(i64::MIN));
    assert!(clamped_int(&json!("1e3")).is_err());
}

#[test]
fn regression_a_late_wall_time_at_a_large_offset_is_its_own_instant() {
    // the wall time was put in UTC before the offset came off, which failed after 9999-12-30 22:00 at any offset
    let late = from_iso_format("9999-12-31T12:00:00+23:00").expect("an ISO time");
    let instant = late.timestamp().expect("within range in UTC");
    assert_eq!(instant.to_string(), "9999-12-30T13:00:00Z");
    let past = from_iso_format("9999-12-31T23:59:59-00:01").expect("an ISO time");
    assert_eq!(past.timestamp(), None);
}

#[test]
fn unit_master_data_ids_past_an_i64_merge_into_the_nearest_one() {
    let master = json!({"game_format": {
        "1": {"id": "99999999999999999999", "format_name": "A"},
        "2": {"id": 1e30, "format_name": "B"},
    }});
    let names = parse_format_names(master.as_object().expect("master data")).expect("formats");
    assert_eq!(names.len(), 1);
    assert!(["A", "B"].contains(&names[&i64::MAX].as_str()), "{names:?}");
}
