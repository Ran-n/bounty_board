/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.672302
+ Revised: 	2026/12/20 01:12:16.128782
*/

//! TCG+'s values where this app holds less than Python: counts past an `i64` and instants past jiff's last one,
//! each held at the end with a warning; plus a value as one line of text and TCG+'s keys in words. Everything else
//! is read by `model/core`'s `python` module.

use crate::TARGET;
use crate::isoformat::from_iso_format;
use bounty_board_core::python::json::{python_repr, python_str};
use bounty_board_core::python::numbers::WholeNumber;
use bounty_board_core::python::repr::quoted;
use bounty_board_core::python::values::{Unreadable, truthy, whole_of};
use bounty_board_core::text::single_spaced;
use jiff::Timestamp;
use serde_json::{Map, Value};

/// Whether `value` is there and true.
pub fn is_set(value: Option<&Value>) -> bool {
    value.is_some_and(truthy)
}

/// Python's `int()` of a JSON value, for counts and other quantities: a number past an `i64` (which Python reads
/// exactly) is read as the nearest `i64`, with a warning.
pub fn clamped_int(value: &Value) -> Result<i64, Unreadable> {
    let whole = whole_of(value)?;
    if let WholeNumber::Past(nearest) = whole {
        tracing::warn!(target: TARGET, "TCG+ number {} is past a 64-bit integer; read as {nearest}", python_repr(value));
    }
    Ok(whole.nearest())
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

/// The value as one line of text, runs of whitespace collapsed; `""` for nothing (any false value).
pub fn clean_text(value: Option<&Value>) -> String {
    match value {
        Some(value) if truthy(value) => single_spaced(&python_str(value)),
        _ => String::new(),
    }
}

/// A TCG+ key in words: `alreadyApplied` / `already_applied` → "already applied".
pub fn key_words(key: &str) -> String {
    let mut spaced = String::with_capacity(key.len() + 4);
    let mut previous = None;
    for c in key.chars() {
        if previous.is_some_and(|p: char| p.is_ascii_lowercase()) && c.is_ascii_uppercase() {
            spaced.push(' ');
        }
        spaced.push(c);
        previous = Some(c);
    }
    spaced.replace('_', " ").to_lowercase()
}
