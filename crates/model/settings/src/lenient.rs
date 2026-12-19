/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:23:22.358822
+ Revised: 	2026/12/15 14:29:26.622824
*/

//! A settings file with a value of the wrong type, read the way the Python app's `_build` read it: every object
//! must be an object (else the file is unreadable), and each other value is taken on its own. One the Rust field
//! can't hold (`"theme": 5`) is logged and takes its default; the rest of the file is kept.

use crate::format::{FormatError, to_value};
use crate::preferences::Settings;
use crate::python_floats::{is_marker, shown};
use crate::writer::TARGET;
use serde_json::{Map, Number, Value};

/// The settings `data` holds, each value that has the wrong type replaced by its default. Every part the
/// settings hold as an object is checked first: serde would read a list there (`[1, 2]`) as the fields in order.
pub(crate) fn lenient(data: Value) -> Result<Settings, FormatError> {
    let defaults = to_value(&Settings::default());
    let mut leaves = Vec::new();
    let shape = defaults.as_object().cloned().unwrap_or_default();
    collect_leaves(&shape, &data, "", &mut leaves)?;
    if let Ok(settings) = serde_json::from_value(data) {
        return Ok(settings);
    }
    // Something in it is not what it should be: each value on its own.
    let mut built = defaults;
    for (pointer, leaf) in leaves {
        take_leaf(&mut built, &pointer, leaf);
    }
    Ok(serde_json::from_value(built)?)
}

/// Each value of `data` at a place `shape` (the defaults) holds something other than an object, with its JSON
/// pointer; an object in `shape` must be one in `data` too.
fn collect_leaves(
    shape: &Map<String, Value>,
    data: &Value,
    pointer: &str,
    leaves: &mut Vec<(String, Value)>,
) -> Result<(), FormatError> {
    let Some(data) = data.as_object().filter(|_| !is_marker(data)) else {
        let place = if pointer.is_empty() { "/" } else { pointer };
        return Err(FormatError::Shape(format!(
            "settings {place} expects an object, got {}",
            shown(data)
        )));
    };
    for (key, default) in shape {
        let (Some(item), at) = (data.get(key), format!("{pointer}/{key}")) else {
            continue;
        };
        match default {
            Value::Object(inner) => collect_leaves(inner, item, &at, leaves)?,
            _ => leaves.push((at, item.clone())),
        }
    }
    Ok(())
}

/// Puts `leaf` at `pointer` in `built` if the settings can hold it there (as it is, or as a whole number when it
/// is a whole float); else leaves the default there and logs it.
fn take_leaf(built: &mut Value, pointer: &str, leaf: Value) {
    let default = built.pointer(pointer).cloned().unwrap_or(Value::Null);
    for candidate in [leaf.clone(), whole_numbers(leaf.clone())] {
        put(built, pointer, candidate);
        if serde_json::from_value::<Settings>(built.clone()).is_ok() {
            return;
        }
    }
    put(built, pointer, default);
    tracing::warn!(
        target: TARGET,
        "settings file: the field {pointer} holds {}, a value of the wrong type; using its default",
        shown(&leaf)
    );
}

fn put(built: &mut Value, pointer: &str, value: Value) {
    if let Some(slot) = built.pointer_mut(pointer) {
        *slot = value;
    }
}

/// Whole floats (`7.0`) as whole numbers, which serde reads into both whole-number and float fields.
fn whole_numbers(value: Value) -> Value {
    match value {
        Value::Number(number) => Value::Number(whole(&number).unwrap_or(number)),
        Value::Array(items) => Value::Array(items.into_iter().map(whole_numbers).collect()),
        other => other,
    }
}

fn whole(number: &Number) -> Option<Number> {
    let float = number.as_f64().filter(|_| number.is_f64())?;
    const LARGEST_EXACT: f64 = 9_007_199_254_740_992.0; // 2^53
    if float.fract() != 0.0 || float.abs() > LARGEST_EXACT {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "whole and within 2^53, checked just above"
    )]
    Some(Number::from(float as i64))
}
