/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:01.030497
+ Revised: 	2026/12/20 01:59:01.461324
*/

//! A JSON value read as the Python app read it, whatever its type: its truth, `int()` and `float()` of it, and its
//! type's name. The services are loose with types (`"16"` or `16`, `"0"` or `false`), so their readers go through
//! these rather than a typed schema. Values come from [`read_json`](super::json::read_json): the numbers only
//! Python reads are taken for what they are.

use super::json::{Special, python_repr, special};
use super::numbers::{WholeNumber, parse_float, parse_whole};
use super::repr::quoted;
pub use super::unreadable::{Unreadable, by_text_key, not_iterable};
use serde_json::Value;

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

/// Python's `int()` of a JSON value: whole numbers, floats cut towards zero, numeric strings, booleans. A number
/// past an `i64` is `Overflow`: for identifiers, which holding them at an `i64`'s ends would merge.
pub fn python_int(value: &Value) -> Result<i64, Unreadable> {
    match whole_of(value)? {
        WholeNumber::Fits(number) => Ok(number),
        WholeNumber::Past(_) => Err(Unreadable::Overflow(format!(
            "{} is too big for this app",
            python_repr(value)
        ))),
    }
}

/// Python's `int()` of a JSON value, told apart when it is past an `i64`.
pub fn whole_of(value: &Value) -> Result<WholeNumber, Unreadable> {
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

/// Python's name of the value's type.
pub fn type_name(value: &Value) -> &'static str {
    if let Some(number) = special(value) {
        return number.type_name();
    }
    match value {
        Value::Null => "'NoneType'",
        Value::Bool(_) => "'bool'",
        Value::Number(number) if number.is_f64() => "'float'",
        Value::Number(_) => "'int'",
        Value::String(_) => "'str'",
        Value::Array(_) => "'list'",
        Value::Object(_) => "'dict'",
    }
}
