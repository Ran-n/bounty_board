/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:55:22.540684
+ Revised: 	2026/12/20 01:11:18.948446
*/

//! The invariants of the Python readers and writers (`python_json`, `python_time`): what they write reads back
//! the same.

use crate::python_json::{Json, dumps, loads};
use crate::python_time::{PythonTime, fromisoformat};
use jiff::Timestamp;
use proptest::prelude::*;

proptest! {
    #[test]
    fn property_a_float_written_as_python_reads_back_the_same(number in any::<f64>()) {
        let read = loads(dumps(&Json::Float(number)).as_bytes()).expect("JSON");
        match read {
            Json::Float(back) if number.is_nan() => prop_assert!(back.is_nan()),
            Json::Float(back) => prop_assert_eq!(back.to_bits(), number.to_bits()),
            other => prop_assert!(false, "not a float: {other:?}"),
        }
    }

    #[test]
    fn property_text_written_as_python_reads_back_the_same(units in proptest::collection::vec(any::<u16>(), 0..40)) {
        let text = Json::Text(units);
        let written = dumps(&text);
        prop_assert!(written.is_ascii());
        prop_assert_eq!(loads(written.as_bytes()), Ok(text));
    }

    #[test]
    fn property_a_whole_number_written_reads_back_the_same(digits in "-?[1-9][0-9]{0,60}") {
        let number = Json::Int(digits.clone());
        prop_assert_eq!(dumps(&number), digits);
        prop_assert_eq!(loads(dumps(&number).as_bytes()), Ok(number));
    }

    #[test]
    fn property_a_utc_time_written_reads_back_the_same(micros in -62_135_596_800_000_000_i64..253_402_207_200_000_000) {
        let moment = Timestamp::from_microsecond(micros).expect("a moment");
        let written = PythonTime::utc(moment).isoformat();
        let units: Vec<u16> = written.encode_utf16().collect();
        let read = fromisoformat(&units).expect("an ISO time");
        prop_assert_eq!(read.timestamp(), moment);
        prop_assert_eq!(read.isoformat(), written);
    }
}

#[test]
fn unit_nesting_past_the_limit_is_refused_not_a_stack_overflow() {
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(loads(deep.as_bytes()).is_err());
}

#[test]
fn unit_a_server_answer_is_read_as_json_loads_reads_it() {
    use crate::ports::ServerAnswer;
    use serde_json::json;
    let raw = br#"{"a": [1, -2, 18446744073709551615, 123456789012345678901234567890, 1.5, NaN, Infinity],
        "b": true, "c": null, "d": "\ud800x", "e": {"f": "g"}, "a": [0]}"#;
    let body = ServerAnswer::body_from(raw).expect("an object");
    assert_eq!(
        serde_json::Value::Object(body),
        json!({"a": [0], "b": true, "c": null, "d": "\u{fffd}x", "e": {"f": "g"}})
    );
    let numbers = ServerAnswer::body_from(
        br#"{"n": [1, -2, 18446744073709551615, 123456789012345678901234567890, 1.5, NaN, -Infinity]}"#,
    )
    .expect("an object");
    assert_eq!(
        numbers["n"],
        json!([
            1,
            -2,
            18_446_744_073_709_551_615_u64,
            1.234_567_890_123_456_8e29,
            1.5,
            null,
            null
        ])
    );
    for not_an_object in [&b"[1]"[..], b"", b"{", b"\"text\""] {
        assert_eq!(ServerAnswer::body_from(not_an_object), None);
    }
}

/// The port's own `repr` kept the characters Python doesn't count as printable (the one difference it named); the
/// shared one escapes them all.
#[test]
fn regression_text_in_a_repr_is_escaped_as_python_escapes_it() {
    let value = loads(
        r#"["a\u200b", "\ud800x", "\u00a0\u00e9", "\ud83d\ude00", {"it's": 1e16}]"#.as_bytes(),
    )
    .expect("JSON");
    assert_eq!(
        value.python_str(),
        "['a\\u200b', '\\ud800x', '\\xa0\u{e9}', '\u{1f600}', {\"it's\": 1e+16}]"
    );
}
