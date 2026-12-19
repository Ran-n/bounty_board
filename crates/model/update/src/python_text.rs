/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 00:37:12.540681
+ Revised: 	2026/12/16 00:48:14.305539
*/

//! Python's text forms the updater shows or reads: `repr()` of text (the not-a-version error quotes it) and
//! `str()` of a JSON value (the 0.x helper's `result.json` and a forge's answer are read through it).
//!
//! Two named limits of `serde_json`, where Python's `json.loads` reads further: an object's keys come sorted,
//! where Python keeps the document's order, and a whole number past 64 bits is a float (`1e+20`), where Python
//! keeps every digit. No field the updater reads is an object or such a number, so only a record no app ever
//! wrote would show either.

mod printable;

use bounty_board_settings::python_json::python_float;
use printable::NOT_PRINTABLE;
use serde_json::Value;
use std::cmp::Ordering;

/// Python's `str()` of a JSON value: text as it is, anything else as [`python_repr`] (`None`, `True`, `1e+22`,
/// `[1, 'a']`).
pub fn python_str(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => python_repr(other),
    }
}

/// Python's `repr()` of a JSON value.
pub fn python_repr(value: &Value) -> String {
    match value {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Number(number) if number.is_f64() => number
            .as_f64()
            .map_or_else(|| number.to_string(), python_float),
        Value::Number(whole) => whole.to_string(),
        Value::String(text) => quoted(text),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(python_repr).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Object(fields) => {
            let fields: Vec<String> = fields
                .iter()
                .map(|(name, item)| format!("{}: {}", quoted(name), python_repr(item)))
                .collect();
            format!("{{{}}}", fields.join(", "))
        }
    }
}

/// Text as Python's `repr` writes it: single quotes unless it holds one and no double quote; the backslash, the
/// quote, `\t`, `\n`, `\r` and every character Python doesn't count as printable escaped.
pub fn quoted(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c == quote => out.extend(['\\', c]),
            c if !is_printable(c) => out.push_str(&code_escape(c)),
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python's `str.isprintable` for one character.
pub fn is_printable(c: char) -> bool {
    let code = u32::from(c);
    if code < 0x7f {
        return code >= 0x20;
    }
    NOT_PRINTABLE
        .binary_search_by(|&(first, last)| {
            if last < code {
                Ordering::Less
            } else if first > code {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_err()
}

fn code_escape(c: char) -> String {
    let code = u32::from(c);
    if code <= 0xff {
        format!("\\x{code:02x}")
    } else if code <= 0xffff {
        format!("\\u{code:04x}")
    } else {
        format!("\\U{code:08x}")
    }
}
