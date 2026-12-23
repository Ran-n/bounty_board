/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 16:18:30.623764
+ Revised: 	2026/12/15 16:18:30.623764
*/

//! What `json.loads` gave, as a `serde_json` value, for the server's answers: only their text is ever read, so
//! what `serde_json` can't hold becomes the nearest it can (a lone surrogate U+FFFD, `NaN` and the infinities
//! `null`, a whole number past 64 bits a float), and the object is kept, as Python keeps it.

use super::Json;
use serde_json::{Map, Number, Value};

/// `value` as `serde_json` holds it.
pub(super) fn to_value(value: &Json) -> Value {
    match value {
        Json::Null => Value::Null,
        Json::Bool(bool) => Value::Bool(*bool),
        Json::Int(digits) => whole(digits),
        Json::Float(float) => Number::from_f64(*float).map_or(Value::Null, Value::Number),
        Json::Text(units) => Value::String(String::from_utf16_lossy(units)),
        Json::List(items) => Value::Array(items.iter().map(to_value).collect()),
        Json::Object(fields) => Value::Object(object(fields)),
    }
}

/// The fields of an object, by name.
pub(super) fn object(fields: &[(Vec<u16>, Json)]) -> Map<String, Value> {
    fields
        .iter()
        .map(|(name, value)| (String::from_utf16_lossy(name), to_value(value)))
        .collect()
}

/// A whole number: exact when it fits 64 bits, else the nearest float.
fn whole(digits: &str) -> Value {
    if let Ok(number) = digits.parse::<i64>() {
        return Value::from(number);
    }
    if let Ok(number) = digits.parse::<u64>() {
        return Value::from(number);
    }
    let float = digits.parse::<f64>().ok().and_then(Number::from_f64);
    float.map_or(Value::Null, Value::Number)
}
