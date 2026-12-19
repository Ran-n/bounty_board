/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.695272
+ Revised: 	2026/12/15 16:19:27.872859
*/

//! Python's text forms of TCG+'s JSON values: `str()` and `repr()` of any value, a value as one line of text, a
//! value's type name, and TCG+'s keys in words.

use crate::json::special;
use crate::values::truthy;
use bounty_board_core::text::single_spaced;
use bounty_board_settings::python_json::python_float;
use serde_json::Value;

/// Python's `str()` of a JSON value: `None`, `True`, `7`, `1.5`, `[1, 'a']`, `{'k': 'v'}`.
pub fn python_str(value: &Value) -> String {
    match value {
        Value::String(text) if special(value).is_none() => text.clone(),
        other => python_repr(other),
    }
}

/// Python's `repr()` of a JSON value (strings quoted as Python quotes them).
pub fn python_repr(value: &Value) -> String {
    if let Some(number) = special(value) {
        return number.repr();
    }
    match value {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Number(number) => match (number.as_i64(), number.as_u64()) {
            (Some(n), _) => n.to_string(),
            (None, Some(n)) => n.to_string(),
            _ => python_float(number.as_f64().unwrap_or(f64::NAN)),
        },
        Value::String(text) => quoted(text),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(python_repr).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Object(map) => {
            let items: Vec<String> = map
                .iter()
                .map(|(key, value)| format!("{}: {}", quoted(key), python_repr(value)))
                .collect();
            format!("{{{}}}", items.join(", "))
        }
    }
}

/// A string as Python's `repr` writes it: single quotes unless it holds one and no double quote.
pub(crate) fn quoted(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => out.extend(['\\', c]),
            c if u32::from(c) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\x{:02x}", u32::from(c)))
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// The value as one line of text, runs of whitespace collapsed; `""` for nothing (any false value).
pub fn clean_text(value: Option<&Value>) -> String {
    match value {
        Some(value) if truthy(value) => single_spaced(&python_str(value)),
        _ => String::new(),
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
