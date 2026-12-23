/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 14:29:26.973045
+ Revised: 	2026/12/23 15:00:20.116963
*/

//! The floats JSON can't hold (`NaN`, `Infinity`, `-Infinity`), which Python's `json.dumps` writes and
//! `json.loads` reads back as bare literals, in a settings file.
//!
//! Reading: [`marked`] turns each bare literal outside a string into a marker object (`{"\u0000python_float":
//! "NaN"}`), which a [`Value`] can hold, and the float settings read it back ([`optional`], and the window sizes
//! through [`float_of_marker`]). Any other setting refuses the marker, so there it is a value of the wrong type,
//! and an object where one is expected is not one ([`is_marker`]). [`kind`] says what a value is, a marker being
//! the literals again, for the log.
//!
//! Writing: serde_json writes a float it can't hold as `null` before the formatter sees it, so a float setting
//! names the literal ([`write_float`]) for the formatter's `null` to write instead ([`literal_for_null`]).

use serde::{
    Deserialize, Serializer,
    de::{self, MapAccess},
};
use serde_json::Value;
use std::{borrow::Cow, cell::Cell};

/// The key of a marker object. It starts with a NUL, which a settings file never holds in a key.
pub(crate) const MARKER_KEY: &str = "\u{0}python_float";

/// The literals, `-Infinity` before `Infinity` so the sign is taken with it.
const LITERALS: [&str; 3] = ["NaN", "-Infinity", "Infinity"];

thread_local! {
    /// The literal the next `null` written on this thread stands for.
    static PENDING: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// `text` with every bare `NaN`, `Infinity` and `-Infinity` outside a string as a marker object; anything inside a
/// string is left as it is.
pub(crate) fn marked(text: &str) -> Cow<'_, str> {
    if !LITERALS.iter().any(|literal| text.contains(literal)) {
        return Cow::Borrowed(text);
    }
    let bytes = text.as_bytes();
    let (mut out, mut start, mut at, mut in_string) = (String::new(), 0, 0, false);
    while at < bytes.len() {
        let step = match (in_string, bytes[at]) {
            (true, b'\\') => 2, // an escape: the next byte is never the string's end
            (_, b'"') => {
                in_string = !in_string;
                1
            }
            (true, _) => 1,
            (false, _) => match LITERALS
                .iter()
                .find(|l| bytes[at..].starts_with(l.as_bytes()))
            {
                Some(literal) => {
                    out.push_str(&text[start..at]);
                    out.push_str(&marker_text(literal));
                    start = at + literal.len();
                    literal.len()
                }
                None => 1,
            },
        };
        at += step;
    }
    out.push_str(&text[start..]);
    Cow::Owned(out)
}

/// The marker object of `literal`, as JSON text (also how serde_json writes it compactly).
fn marker_text(literal: &str) -> String {
    format!("{{\"\\u0000python_float\":\"{literal}\"}}")
}

/// Whether `value` is a marker object.
pub(crate) fn is_marker(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.len() == 1 && object.contains_key(MARKER_KEY))
}

/// What `value` is, for the log: never the value itself, which can be an address or a chat ID, and the log goes in the
/// diagnostics zip as it is.
pub(crate) fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a yes or no",
        Value::Number(_) => "a number",
        Value::String(_) => "a text",
        Value::Array(_) => "a list",
        Value::Object(_) if is_marker(value) => "a number",
        Value::Object(_) => "an object",
    }
}

/// The float a literal names.
fn float_of(literal: &str) -> Option<f64> {
    match literal {
        "NaN" => Some(f64::NAN),
        "Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        _ => None,
    }
}

/// The float of a marker object whose entries `map` gives (a window size's visitor reads one with it).
pub(crate) fn float_of_marker<'de, A: MapAccess<'de>>(mut map: A) -> Result<f64, A::Error> {
    let entry: Option<(String, String)> = map.next_entry()?;
    let float = entry
        .filter(|(key, _)| key == MARKER_KEY)
        .and_then(|(_, literal)| float_of(&literal));
    let rest: Option<(de::IgnoredAny, de::IgnoredAny)> = map.next_entry()?;
    float
        .filter(|_| rest.is_none())
        .ok_or_else(|| de::Error::custom("an object that is no float"))
}

/// What a float setting holds in the file: a number or a marker.
#[derive(Deserialize)]
#[serde(untagged)]
enum FloatRead {
    Number(f64),
    Marker(Marker),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    #[serde(rename = "\u{0}python_float")]
    literal: String,
}

/// `value` written as Python writes it: a float JSON can't hold as its bare literal (through the formatter).
pub(crate) fn write_float<S: Serializer>(value: f64, serializer: S) -> Result<S::Ok, S::Error> {
    if value.is_finite() {
        return serializer.serialize_f64(value);
    }
    let literal = if value.is_nan() {
        "NaN"
    } else if value > 0.0 {
        "Infinity"
    } else {
        "-Infinity"
    };
    PENDING.set(Some(literal));
    let written = serializer.serialize_f64(value);
    PENDING.set(None); // a serializer that wrote no `null` (`to_value`) leaves nothing for the next one
    written
}

/// The literal the `null` being written stands for, when a float setting named one.
pub(crate) fn literal_for_null() -> Option<&'static str> {
    PENDING.take()
}

/// `#[serde(with)]` for an `Option<f64>` setting: a number, `null`, or a literal JSON can't hold.
pub(crate) mod optional {
    use super::{FloatRead, float_of, write_float};
    use serde::{Deserialize, Deserializer, Serializer, de};

    pub(crate) fn serialize<S: Serializer>(
        value: &Option<f64>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(float) => write_float(*float, serializer),
            None => serializer.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<f64>, D::Error> {
        match Option::<FloatRead>::deserialize(deserializer)? {
            None => Ok(None),
            Some(FloatRead::Number(float)) => Ok(Some(float)),
            Some(FloatRead::Marker(marker)) => float_of(&marker.literal)
                .map(Some)
                .ok_or_else(|| de::Error::custom(format!("{:?} is no float", marker.literal))),
        }
    }
}
