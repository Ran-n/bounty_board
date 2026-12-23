/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:55:22.244979
+ Revised: 	2026/12/20 01:11:17.740804
*/

//! Values written as `json.dumps(value, separators=(",", ":"))` writes them (`ensure_ascii`).

use super::Json;
use bounty_board_core::python::repr::float_json;
use std::fmt::Write;

/// `value` as `json.dumps(value, separators=(",", ":"))` writes it.
pub(crate) fn dumps(value: &Json) -> String {
    let mut out = String::new();
    dump(value, &mut out);
    out
}

fn dump(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Int(digits) => out.push_str(digits),
        Json::Float(number) => out.push_str(&float_json(*number)),
        Json::Text(units) => out.push_str(&quoted_units(units)),
        Json::List(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                out.push_str(if index == 0 { "" } else { "," });
                dump(item, out);
            }
            out.push(']');
        }
        Json::Object(fields) => {
            out.push('{');
            for (index, (name, item)) in fields.iter().enumerate() {
                out.push_str(if index == 0 { "" } else { "," });
                out.push_str(&quoted_units(name));
                out.push(':');
                dump(item, out);
            }
            out.push('}');
        }
    }
}

/// A JSON string as `json.dumps` writes it (`ensure_ascii`).
pub(crate) fn quoted(text: &str) -> String {
    quoted_units(&text.encode_utf16().collect::<Vec<_>>())
}

pub(super) fn quoted_units(units: &[u16]) -> String {
    let mut out = String::with_capacity(units.len() + 2);
    out.push('"');
    for &unit in units {
        match unit {
            0x22 => out.push_str("\\\""),
            0x5C => out.push_str("\\\\"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0x08 => out.push_str("\\b"),
            0x0C => out.push_str("\\f"),
            0x20..=0x7E => out.push(char::from(u8::try_from(unit).unwrap_or_default())),
            other => {
                let _ = write!(out, "\\u{other:04x}");
            }
        }
    }
    out.push('"');
    out
}
