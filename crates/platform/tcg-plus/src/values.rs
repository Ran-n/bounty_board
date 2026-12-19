/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.672302
+ Revised: 	2026/12/15 19:09:10.578323
*/

//! TCG+'s JSON values read as the Python app read them: their truthiness, `int()`/`float()` of any value, and
//! the instants TCG+ writes (their text forms are in `python_text`). TCG+ is loose with types (`"16"` or `16`, `"0"` or
//! `false`), so every reader goes through these rather than a typed schema.

use crate::TARGET;
use crate::isoformat::from_iso_format;
use crate::json::{Special, special};
pub use crate::unreadable::{Unreadable, by_text_key};

use crate::python_text::{python_repr, python_str, quoted, type_name};
use bounty_board_stores::python_numbers::{WholeNumber, parse_float, parse_whole};
use jiff::Timestamp;
use serde_json::{Map, Value};

/// Python's truth value: `null`, `false`, `0`, `""`, `[]` and `{}` are false.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// Whether `value` is there and true.
pub fn is_set(value: Option<&Value>) -> bool {
    value.is_some_and(truthy)
}

/// Python's `int()` of a JSON value: whole numbers, floats cut towards zero, numeric strings, booleans. A number
/// past an `i64` is `Overflow`: for identifiers, which [`clamped_int`] would merge.
pub fn python_int(value: &Value) -> Result<i64, Unreadable> {
    match whole(value)? {
        WholeNumber::Fits(number) => Ok(number),
        WholeNumber::Past(_) => Err(Unreadable::Overflow(format!(
            "{} is too big for this app",
            python_repr(value)
        ))),
    }
}

/// Python's `int()` of a JSON value, for counts and other quantities: a number past an `i64` (which Python reads
/// exactly) is read as the nearest `i64`, with a warning.
pub fn clamped_int(value: &Value) -> Result<i64, Unreadable> {
    let whole = whole(value)?;
    if let WholeNumber::Past(nearest) = whole {
        tracing::warn!(target: TARGET, "TCG+ number {} is past a 64-bit integer; read as {nearest}", python_repr(value));
    }
    Ok(whole.nearest())
}

fn whole(value: &Value) -> Result<WholeNumber, Unreadable> {
    if let Some(number) = special(value) {
        return special_whole(number);
    }
    match value {
        Value::Bool(flag) => Ok(WholeNumber::Fits(i64::from(*flag))),
        Value::Number(number) => Ok(number_whole(number)),
        Value::String(text) => parse_whole(text).ok_or_else(|| {
            Unreadable::Value(format!(
                "invalid literal for int() with base 10: {}",
                quoted(text)
            ))
        }),
        other => Err(Unreadable::Type(format!(
            "int() argument must be a string, a bytes-like object or a real number, not {}",
            type_name(other)
        ))),
    }
}

/// Python's `int()` of a number serde_json can't hold: an integer past an `i64` (and a `u64`), or a float that is not
/// finite and can't be one.
fn special_whole(number: Special<'_>) -> Result<WholeNumber, Unreadable> {
    match number {
        Special::Int(digits) if digits.starts_with('-') => Ok(WholeNumber::Past(i64::MIN)),
        Special::Int(_) => Ok(WholeNumber::Past(i64::MAX)),
        Special::Float(nan) if nan.is_nan() => Err(Unreadable::Value(
            "cannot convert float NaN to integer".to_owned(),
        )),
        Special::Float(_) => Err(Unreadable::Overflow(
            "cannot convert float infinity to integer".to_owned(),
        )),
    }
}

/// A JSON number cut towards zero. JSON has no infinite number, so every one has a nearest `i64`.
fn number_whole(number: &serde_json::Number) -> WholeNumber {
    if let Some(whole) = number.as_i64() {
        return WholeNumber::Fits(whole);
    }
    // past an i64 when it is past a u64 too. A float is never exact so far out: -2^63 is also what serde_json makes
    // of a whole number just below an i64 (-2^63 - 1), so it counts as past, on both sides alike.
    let cut = number.as_f64().unwrap_or(f64::INFINITY).trunc();
    #[expect(
        clippy::cast_precision_loss,
        reason = "the bounds of an i64 as floats, to compare"
    )]
    let fits = cut > i64::MIN as f64 && cut < i64::MAX as f64;
    if !fits {
        return WholeNumber::Past(if cut < 0.0 { i64::MIN } else { i64::MAX });
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number within an i64's bounds"
    )]
    WholeNumber::Fits(cut as i64)
}

/// Python's `float()` of a JSON value.
pub fn python_float_of(value: &Value) -> Result<f64, Unreadable> {
    match special(value) {
        Some(Special::Float(number)) => return Ok(number),
        Some(Special::Int(digits)) => {
            return parse_float(digits)
                .filter(|number| number.is_finite())
                .ok_or_else(|| {
                    Unreadable::Overflow("int too large to convert to float".to_owned())
                });
        }
        None => {}
    }
    match value {
        Value::Bool(flag) => Ok(f64::from(u8::from(*flag))),
        Value::Number(number) => Ok(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => parse_float(text).ok_or_else(|| {
            Unreadable::Value(format!(
                "could not convert string to float: {}",
                quoted(text)
            ))
        }),
        other => Err(Unreadable::Type(format!(
            "float() argument must be a string or a real number, not {}",
            type_name(other)
        ))),
    }
}

/// The value as a whole number ([`clamped_int`]); 0 for nothing or anything unreadable. Only an infinity is an
/// `Err` (`Overflow`), which Python's `whole_number` let through: the event it is in can't be read.
pub fn whole_number(value: Option<&Value>) -> Result<i64, Unreadable> {
    let Some(value) = value else {
        return Ok(0);
    };
    Ok(passed_over(clamped_int(value))?.unwrap_or(0))
}

/// What Python's `except (TypeError, ValueError)` makes of a read: the value, `None` when it failed, the error
/// when it is one Python didn't catch (an overflow).
pub(crate) fn passed_over<T>(read: Result<T, Unreadable>) -> Result<Option<T>, Unreadable> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(overflow @ Unreadable::Overflow(_)) => Err(overflow),
        Err(_) => Ok(None),
    }
}

/// The last whole second jiff can hold (9999-12-30 22:00:00 UTC): an instant TCG+ writes after it (Python's
/// last is a day later) is read as it.
pub const LAST_INSTANT: Timestamp = Timestamp::constant(253_402_207_200, 0);

/// An ISO date-time (UTC when it has no offset); `None` for nothing. `Err` when unreadable; an instant past
/// [`LAST_INSTANT`] is read as it, with a warning.
pub fn moment(value: Option<&Value>) -> Result<Option<Timestamp>, Unreadable> {
    let Some(value) = value.filter(|value| truthy(value)) else {
        return Ok(None);
    };
    let text = python_str(value);
    let parsed = from_iso_format(&text)
        .ok_or_else(|| Unreadable::Value(format!("Invalid isoformat string: {}", quoted(&text))))?;
    Ok(Some(parsed.timestamp().unwrap_or_else(|| {
        tracing::warn!(target: TARGET, "TCG+ time {} is past the last instant this app knows; read as {LAST_INSTANT}", quoted(&text));
        LAST_INSTANT
    })))
}

/// `map[key]`, or Python's `KeyError`.
pub fn key<'a>(map: &'a Map<String, Value>, name: &str) -> Result<&'a Value, Unreadable> {
    map.get(name).ok_or_else(|| Unreadable::key(name))
}
