/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.947348
+ Revised: 	2026/12/23 04:18:08.251280
*/

//! The hand-ported rules against what the Python app computes (`scripts/goldens/a1.py` at tag `v1.0.0`): how typed
//! keys read, how base64url text decodes, the check message, what claims a token carries, and Python's JSON and ISO
//! time readers.
//!
//! One named exception: a whole number or a moment past what Rust holds (64 bits; jiff's years) is held at the
//! nearest one Rust has, which every licence rule decides the same way.

use crate::base64url::{b64decode, b64encode};
use crate::claims::{check_message, unverified_claims};
use crate::key::normalize_key;
use crate::python_json::{dumps, loads};
use crate::python_time::fromisoformat;
use jiff::Timestamp;
use serde_json::{Value, json};

fn golden(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("a golden isn't JSON: {error}"))
}

fn cases(value: &Value) -> &Vec<Value> {
    value.as_array().expect("a list of cases")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes hex `text` stands for.
pub(super) fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).expect("a byte"))
        .collect()
}

/// A claim of the golden as Rust holds it: a whole number past 64 bits (written as its digits) is the nearest
/// 64-bit one (the named exception).
fn held(name: &str, value: &Value) -> Value {
    match value {
        Value::String(digits) if ["iat", "exp", "lic_exp"].contains(&name) => {
            json!(if digits.starts_with('-') {
                i64::MIN
            } else {
                i64::MAX
            })
        }
        other => other.clone(),
    }
}

#[test]
fn golden_typed_keys_read_as_in_python() {
    let keys = golden(include_str!("../../goldens/keys.json"));
    for case in cases(&keys["keys"]) {
        let typed = case[0].as_str().expect("a typed key");
        assert_eq!(
            normalize_key(typed).as_deref(),
            case[1].as_str(),
            "{typed:?}"
        );
    }
}

#[test]
fn golden_base64url_reads_as_in_python() {
    let keys = golden(include_str!("../../goldens/keys.json"));
    for case in cases(&keys["base64"]) {
        let text = case[0].as_str().expect("a text");
        assert_eq!(
            b64decode(text).map(|bytes| hex(&bytes)).as_deref(),
            case[1].as_str(),
            "{text:?}"
        );
    }
    for case in cases(&keys["encode"]) {
        let data = unhex(case[0].as_str().expect("hex"));
        assert_eq!(b64encode(&data), case[1].as_str().expect("base64url"));
    }
}

#[test]
fn golden_the_check_message_is_pythons() {
    let keys = golden(include_str!("../../goldens/keys.json"));
    let nonce: Vec<u8> = (0..32).collect();
    let message = check_message(
        "01900000-0000-7000-8000-000000000001",
        "01900000-0000-7000-8000-000000000002",
        &nonce,
    );
    assert_eq!(Some(message.as_str()), keys["check_message"].as_str());
}

#[test]
fn golden_tokens_carry_the_claims_python_reads() {
    let tokens = golden(include_str!("../../goldens/claims.json"));
    for case in cases(&tokens) {
        let token = case[0].as_str().expect("a token");
        let read = unverified_claims(token).map(|claims| {
            json!({
                "aud": claims.aud, "act": claims.act, "dev": claims.dev, "iat": claims.iat, "exp": claims.exp,
                "lic_exp": claims.lic_exp, "test": claims.test,
            })
        });
        let expected = match &case[1] {
            Value::Object(claims) => claims
                .iter()
                .map(|(name, value)| (name.clone(), held(name, value)))
                .collect(),
            other => other.clone(),
        };
        assert_eq!(read.unwrap_or(Value::Null), expected, "{token}");
    }
}

#[test]
fn golden_json_reads_and_writes_as_in_python() {
    let texts = golden(include_str!("../../goldens/python_json.json"));
    for case in cases(&texts) {
        let raw = unhex(case[0].as_str().expect("hex"));
        let written = loads(&raw).ok().map(|value| dumps(&value));
        let shown = String::from_utf8_lossy(&raw);
        assert_eq!(written.as_deref(), case[1].as_str(), "{shown}");
    }
}

/// A moment in microseconds since the epoch, as Rust holds it: past jiff's years, its first or last moment.
fn held_moment(micros: i64) -> i64 {
    let held = Timestamp::from_microsecond(micros).unwrap_or(if micros < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    });
    held.as_microsecond()
}

#[test]
fn golden_times_read_and_write_as_in_python() {
    let times = golden(include_str!("../../goldens/python_times.json"));
    for case in cases(&times) {
        let units: Vec<u16> = cases(&case[0])
            .iter()
            .map(|unit| u16::try_from(unit.as_u64().expect("a unit")).expect("16 bits"))
            .collect();
        let read = fromisoformat(&units)
            .map(|time| json!([time.isoformat(), time.timestamp().as_microsecond()]));
        let expected = case[1].as_array().map(|python| {
            let micros = python[1].as_i64().expect("microseconds");
            json!([python[0], held_moment(micros)])
        });
        let shown = String::from_utf16_lossy(&units);
        assert_eq!(read, expected, "{shown:?}");
    }
}
