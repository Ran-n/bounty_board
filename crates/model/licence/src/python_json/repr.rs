/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:55:22.287326
+ Revised: 	2026/12/15 15:55:22.287326
*/

//! Values as Python's `str()` and `repr()` write what `json.loads` gave: `None`, `True`, `1.5`, `inf`,
//! `[1, 'a']`, `{'a': None}`.
//!
//! One named exception: text is escaped as Python does for ASCII, C1 controls and lone surrogates, and every other
//! character is kept (Python also escapes the few it doesn't count as printable, which needs Unicode's tables).

use super::Json;
use super::dump::float_repr;
use std::fmt::Write;

/// `str(value)`: text as it is, anything else as `repr`.
pub(super) fn python_str(value: &Json) -> String {
    match value {
        Json::Text(units) => String::from_utf16_lossy(units),
        other => python_repr(other),
    }
}

fn python_repr(value: &Json) -> String {
    match value {
        Json::Null => "None".to_owned(),
        Json::Bool(true) => "True".to_owned(),
        Json::Bool(false) => "False".to_owned(),
        Json::Int(digits) => digits.clone(),
        Json::Float(number) => float_str(*number),
        Json::Text(units) => text_repr(units),
        Json::List(items) => {
            let items: Vec<String> = items.iter().map(python_repr).collect();
            format!("[{}]", items.join(", "))
        }
        Json::Object(fields) => {
            let fields: Vec<String> = fields
                .iter()
                .map(|(name, item)| format!("{}: {}", text_repr(name), python_repr(item)))
                .collect();
            format!("{{{}}}", fields.join(", "))
        }
    }
}

fn float_str(number: f64) -> String {
    if number.is_nan() {
        return "nan".to_owned();
    }
    if number.is_infinite() {
        return if number > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    float_repr(number)
}

/// `repr` of text: single quotes, double ones when it holds a single quote and no double one.
fn text_repr(units: &[u16]) -> String {
    let has = |quote: u16| units.contains(&quote);
    let quote = if has(0x27) && !has(0x22) { '"' } else { '\'' };
    let mut out = String::from(quote);
    for point in char::decode_utf16(units.iter().copied()) {
        match point {
            Ok(character) => escape_into(character, quote, &mut out),
            Err(lone) => {
                let _ = write!(out, "\\u{:04x}", lone.unpaired_surrogate());
            }
        }
    }
    out.push(quote);
    out
}

fn escape_into(character: char, quote: char, out: &mut String) {
    match character {
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        _ if character == quote => {
            out.push('\\');
            out.push(quote);
        }
        '\0'..='\u{1f}' | '\u{7f}'..='\u{a0}' | '\u{ad}' => {
            let _ = write!(out, "\\x{:02x}", u32::from(character));
        }
        other => out.push(other),
    }
}
