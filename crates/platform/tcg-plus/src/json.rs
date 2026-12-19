/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 16:19:31.988861
+ Revised: 	2026/12/15 19:09:10.401794
*/

//! Python's `json.loads` (and `response.json()`): the JSON serde_json reads, plus the numbers only Python reads.
//!
//! Python reads `NaN`, `Infinity` and `-Infinity` as floats, a number too large for a float (`1e400`) as an
//! infinity, and an integer of any length exactly; serde_json refuses the first ones and rounds the last. So that
//! one such value doesn't lose a whole answer, [`read_json`] first writes each of them as a marked string (the
//! noncharacter [`MARK`] and Python's `repr` of the number: `nan`, `inf`, `-inf`, the digits), and the readers of
//! `values` and `python_text` read a marked string as the number it stands for ([`special`]). Text that only looks
//! like these numbers, inside a string, is left alone.

pub use crate::json_error::{BytesRefused, JsonDecodeError};

use crate::json_error::utf8_error;
use crate::json_scan::{Given, python_error};
use serde_json::Value;
use std::borrow::Cow;

/// The first character of a marked number: a Unicode noncharacter, which no TCG+ or Nominatim text carries.
pub const MARK: char = '\u{fdd0}';

/// A number serde_json can't hold, read from its marked string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Special<'a> {
    /// `NaN`, `Infinity`, `-Infinity`, or a float past `f64::MAX` (an infinity, as Python reads it).
    Float(f64),
    /// An integer past both an `i64` and a `u64`: its digits, with its sign.
    Int(&'a str),
}

impl Special<'_> {
    /// Python's `repr` of the number: `nan`, `inf`, `-inf` or the digits.
    pub fn repr(&self) -> String {
        match self {
            Self::Float(number) if number.is_nan() => "nan".to_owned(),
            Self::Float(number) if *number > 0.0 => "inf".to_owned(),
            Self::Float(_) => "-inf".to_owned(),
            Self::Int(digits) => (*digits).to_owned(),
        }
    }

    /// Python's name of the number's type.
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Float(_) => "'float'",
            Self::Int(_) => "'int'",
        }
    }
}

/// `text` read as Python's `json.loads` reads it (see the module's note); `Err` with Python's words when it
/// refuses it. Where serde_json refuses a text Python reads (a lone surrogate escape, very deep nesting), the
/// words are serde_json's.
pub fn read_json(text: &str) -> Result<Value, JsonDecodeError> {
    read(text, Given::Text)
}

/// An answer's bytes read as Python's `json.loads` reads bytes (`response.json()`): decoded as UTF-8, a leading
/// byte order mark (`utf-8-sig`) no part of the text and a further one no value; `Err` in Python's words.
pub fn read_json_bytes(bytes: &[u8]) -> Result<Value, BytesRefused> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes)
        .map_err(|error| BytesRefused::Decode(utf8_error(bytes, &error)))?;
    read(text, Given::Bytes).map_err(BytesRefused::Json)
}

fn read(text: &str, given: Given) -> Result<Value, JsonDecodeError> {
    serde_json::from_str(&marked(text)).map_err(|refused| {
        JsonDecodeError::new(python_error(text, given).unwrap_or_else(|| refused.to_string()))
    })
}

/// The number a marked string stands for; `None` for any other value.
pub fn special(value: &Value) -> Option<Special<'_>> {
    let Value::String(text) = value else {
        return None;
    };
    let form = text.strip_prefix(MARK)?;
    match form {
        "nan" => Some(Special::Float(f64::NAN)),
        "inf" => Some(Special::Float(f64::INFINITY)),
        "-inf" => Some(Special::Float(f64::NEG_INFINITY)),
        _ => {
            let digits = form.strip_prefix('-').unwrap_or(form);
            let whole = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
            (whole && !fits(form)).then_some(Special::Int(form))
        }
    }
}

/// The value's text when it is a JSON string (and not a marked number).
pub fn as_text(value: &Value) -> Option<&str> {
    match value {
        Value::String(text) if special(value).is_none() => Some(text),
        _ => None,
    }
}

/// `text` with each number serde_json can't hold written as a marked string; `text` itself when there is none.
fn marked(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let (mut copied, mut at) = (0, 0);
    while at < bytes.len() {
        match bytes[at] {
            b'"' => at = string_end(bytes, at),
            b'-' | b'0'..=b'9' | b'N' | b'I' => {
                let (end, replacement) = token(&text[at..]);
                if let Some(replacement) = replacement {
                    out.push_str(&text[copied..at]);
                    out.push_str(&replacement);
                    copied = at + end;
                }
                at += end;
            }
            _ => at += 1,
        }
    }
    if copied == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[copied..]);
    Cow::Owned(out)
}

/// Whether serde_json holds the integer `digits` exactly (as an `i64` or a `u64`).
fn fits(digits: &str) -> bool {
    digits.parse::<i64>().is_ok() || digits.parse::<u64>().is_ok()
}

/// Where the string opening at `start` ends (just after its closing quote, or the end of the text).
fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

/// The length of the token `rest` starts with, and the text to read in its place: the marked form of a number
/// serde_json can't hold, `0` for the integer `-0` (Python's `0`, serde_json's float `-0.0`); `None` to keep it.
fn token(rest: &str) -> (usize, Option<String>) {
    for (word, form) in [("NaN", "nan"), ("Infinity", "inf"), ("-Infinity", "-inf")] {
        if rest.starts_with(word) {
            return (word.len(), Some(marked_form(form)));
        }
    }
    let Some((end, float)) = number_end(rest.as_bytes()) else {
        return (1, None);
    };
    let number = &rest[..end];
    let replacement = if float {
        let value: f64 = number.parse().unwrap_or(f64::NAN);
        value
            .is_infinite()
            .then(|| marked_form(&Special::Float(value).repr()))
    } else if number == "-0" {
        Some("0".to_owned())
    } else {
        (!fits(number)).then(|| marked_form(number))
    };
    (end, replacement)
}

/// A number's marked string, as JSON text.
fn marked_form(repr: &str) -> String {
    format!("\"{MARK}{repr}\"")
}

/// Python's JSON number, `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][-+]?[0-9]+)?`, at the start of `bytes`: its length and
/// whether it is a float (a fraction or an exponent); `None` when there is none.
fn number_end(bytes: &[u8]) -> Option<(usize, bool)> {
    let digits_from = |at: usize| {
        bytes[at.min(bytes.len())..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let mut at = usize::from(bytes.first() == Some(&b'-'));
    let whole = match bytes.get(at) {
        Some(b'0') => 1,
        Some(b'1'..=b'9') => digits_from(at),
        _ => return None,
    };
    at += whole;
    let mut float = false;
    if bytes.get(at) == Some(&b'.') && digits_from(at + 1) > 0 {
        at += 1 + digits_from(at + 1);
        float = true;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'-' | b'+')));
        let exponent = digits_from(at + 1 + sign);
        if exponent > 0 {
            at += 1 + sign + exponent;
            float = true;
        }
    }
    Some((at, float))
}
