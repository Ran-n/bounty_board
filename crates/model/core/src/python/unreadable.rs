/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:06:21.897816
+ Revised: 	2026/12/20 01:59:01.428245
*/

//! What Python raised reading a JSON answer's values, and its two text forms: the `repr()` the TCG+ layout
//! errors carry (`KeyError('lat')`) and the `{type}: {str}` the geocoder writes (`KeyError: 'lat'`).

use super::json::special;
use super::repr::quoted;
use super::values::type_name;
use serde_json::Value;
use std::fmt;

/// What Python raises reading a value as a number (or a key): the reason an answer is unreadable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// `KeyError`: a key that should be there isn't; Python's `repr` of the key (`'lat'`, `0`).
    Key(String),
    /// `TypeError`: the value is of a type that can't be read so.
    Type(String),
    /// `AttributeError`: the value has no such method (`'str' object has no attribute 'get'`).
    Attribute(String),
    /// `ValueError`: the value has the right type but can't be read.
    Value(String),
    /// `OverflowError`: a number too big (an identifier past an `i64`, or a time past what a zone can hold).
    Overflow(String),
}

impl Unreadable {
    /// `KeyError` for a missing text key.
    pub fn key(name: &str) -> Self {
        Self::Key(quoted(name))
    }

    /// Python's name of the error's type and its `str()`, as `f"{type(ex).__name__}: {ex}"` writes them:
    /// `KeyError: 'lat'`, `TypeError: 'int' object is not subscriptable`.
    pub fn name_and_text(&self) -> String {
        let (kind, what) = self.parts();
        format!("{kind}: {what}")
    }

    fn parts(&self) -> (&'static str, &str) {
        match self {
            Self::Key(key) => ("KeyError", key),
            Self::Type(what) => ("TypeError", what),
            Self::Attribute(what) => ("AttributeError", what),
            Self::Value(what) => ("ValueError", what),
            Self::Overflow(what) => ("OverflowError", what),
        }
    }
}

impl fmt::Display for Unreadable {
    /// Python's `repr()` of the error: `KeyError('lat')`, `TypeError("'int' object is not subscriptable")`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) => write!(f, "KeyError({key})"),
            other => {
                let (kind, what) = other.parts();
                write!(f, "{kind}({})", quoted(what))
            }
        }
    }
}

/// Python's `TypeError` for going through `value`, a number, a boolean or `None`, as a list.
pub fn not_iterable(value: &Value) -> Unreadable {
    Unreadable::Type(format!("{} object is not iterable", type_name(value)))
}

/// Python's `TypeError` for `value["name"]` when `value` is not an object (a JSON object is a `dict`).
pub fn by_text_key(value: &Value) -> Unreadable {
    Unreadable::Type(match value {
        Value::Array(_) => "list indices must be integers or slices, not str".to_owned(),
        Value::String(_) if special(value).is_none() => {
            "string indices must be integers, not 'str'".to_owned()
        }
        other => format!("{} object is not subscriptable", type_name(other)),
    })
}
