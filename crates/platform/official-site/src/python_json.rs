/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:16.505214
+ Revised: 	2026/12/20 01:11:46.505436
*/

//! JSON as Python's `json.loads` reads it ([`loads`](crate::json_reader::loads)) and `str()` writes it back:
//! objects keep their keys in document order (a key given twice keeps its first place and its last value),
//! integers keep every digit, `NaN` and `Infinity` are floats, and every value is written as Python writes it.

use bounty_board_core::python::repr::{Pythonic, Text, View, str_of};
use std::borrow::Cow;

/// A JSON value with its objects' keys in document order (the offers are walked in that order) and a key given
/// twice keeping its first place and its last value, as Python's `json.loads` reads it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    /// The integer's decimal digits, as Python writes them (any size: Python's `int` has no bound).
    Int(String),
    Float(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Python's truth value.
    pub(crate) fn truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(value) => *value,
            Self::Int(digits) => digits != "0",
            Self::Float(value) => *value != 0.0,
            Self::Text(text) => !text.is_empty(),
            Self::List(items) => !items.is_empty(),
            Self::Object(entries) => !entries.is_empty(),
        }
    }

    /// Python's `str()`.
    pub(crate) fn python_str(&self) -> String {
        str_of(self)
    }
}

impl<'a> Pythonic<'a> for &'a Json {
    fn view(self) -> View<'a, Self> {
        match self {
            Json::Null => View::Nothing,
            Json::Bool(flag) => View::Bool(*flag),
            Json::Int(digits) => View::Int(Cow::Borrowed(digits)),
            Json::Float(number) => View::Float(*number),
            Json::Text(text) => View::Text(Text::Str(text)),
            Json::List(items) => View::List(items.iter().collect()),
            Json::Object(entries) => View::Object(
                entries
                    .iter()
                    .map(|(key, value)| (Text::Str(key), value))
                    .collect(),
            ),
        }
    }
}
