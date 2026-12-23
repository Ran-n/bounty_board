/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.539236
+ Revised: 	2026/12/15 14:29:26.573802
*/

//! `settings.json` as the Python app reads and writes it.
//!
//! Reading: unknown keys are ignored and missing ones take their defaults; a part that should be an object and
//! isn't makes the file unreadable, as in the Python app. A value of the wrong type (`"theme": 5`) is logged and
//! takes its default, and every other setting is kept (the Python app kept the value itself, which broke the
//! window later; a Rust field can't hold it). A whole number written as a float (`7.0`) is read where a whole
//! number is expected. Store event types learnt since the file was saved follow its "Other" choice
//! (`upgrade_alert_kinds`). The bare `NaN`, `Infinity` and `-Infinity` Python reads (and writes) are read into
//! the float settings ([`crate::python_floats`]); anywhere else they are a value of the wrong type.
//!
//! Writing ([`to_text`]): `json.dumps(…, indent=2)` byte for byte: two-space indents, `": "` between key and
//! value, every character past ASCII escaped (`ñ`), floats as Python writes them (`41.15`, `1e-05`, `1e+16`, `NaN`), a
//! window size the way it was read or set (`1180`, `1400.0`), and no newline at the end. The file itself
//! ([`to_file_text`]) has the line endings of a text file written by Python on this system (CRLF on Windows).

use crate::lenient::lenient;

use crate::preferences::Settings;
use crate::python_floats::marked;
use crate::python_json::python_json;
use bounty_board_core::store_event_kinds::{
    ALL_STORE_EVENT_KINDS, KINDS_KNOWN_UNTIL_0_18, upgrade_alert_kinds,
};
use serde_json::Value;

/// Why a settings text can't be read.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// Not UTF-8 text.
    #[error("not UTF-8 text: {0}")]
    Encoding(#[from] std::str::Utf8Error),
    /// Not JSON.
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    /// JSON, but a part that should be an object isn't.
    #[error("{0}")]
    Shape(String),
}

/// The settings a file's bytes hold (a UTF-8 byte order mark, which Notepad and PowerShell 5.1 add, is skipped).
pub fn from_bytes(bytes: &[u8]) -> Result<Settings, FormatError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let value: Value = serde_json::from_str(&marked(std::str::from_utf8(bytes)?))?;
    from_value(value)
}

/// The settings a parsed file holds (Python's `from_dict`).
pub fn from_value(value: Value) -> Result<Settings, FormatError> {
    lenient(upgraded(value))
}

/// The settings as a JSON value, in the file's order (Python's `to_dict`).
pub fn to_value(settings: &Settings) -> Value {
    serde_json::to_value(settings)
        .unwrap_or_else(|error| panic!("settings always make JSON: {error}"))
}

/// The settings as the file's text (`json.dumps(…, indent=2)`).
pub fn to_text(settings: &Settings) -> String {
    python_json(settings)
}

/// How a text file written by Python on this system ends its lines.
pub const NEWLINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// The settings as the file holds them: [`to_text`] with `newline` ending each line, as Python's text mode writes
/// it ([`NEWLINE`] on this system).
pub fn to_file_text(settings: &Settings, newline: &str) -> String {
    to_text(settings).replace('\n', newline)
}

/// A copy of `settings` as the Python app made one (`from_dict(to_dict(…))`): the store event types to alert for
/// in display order, each once, those learnt since they were chosen following "Other".
pub fn copied(settings: &Settings) -> Settings {
    let mut copy = settings.clone();
    let stores = &mut copy.stores;
    stores.alert_kinds = upgrade_alert_kinds(&stores.alert_kinds, &stores.known_kinds);
    stores.known_kinds = ALL_STORE_EVENT_KINDS.map(str::to_owned).to_vec();
    copy
}

/// The stored JSON brought up to date: store event types learnt since it was saved follow its "Other" choice.
fn upgraded(mut data: Value) -> Value {
    let Some(stores) = data.get_mut("stores").and_then(Value::as_object_mut) else {
        return data;
    };
    let Some(Value::Array(chosen)) = stores.get("alert_kinds") else {
        return data;
    };
    let known: Vec<String> = match stores.get("known_kinds") {
        // Something else than a name in it is no type the app knew.
        Some(Value::Array(known)) => known
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => KINDS_KNOWN_UNTIL_0_18.map(str::to_owned).to_vec(),
    };
    let chosen: Option<Vec<String>> = chosen
        .iter()
        .map(|v| v.as_str().map(str::to_owned))
        .collect();
    // Something else than a name among those chosen is read as it is, and found wrong there.
    if let Some(chosen) = chosen {
        let kinds = upgrade_alert_kinds(&chosen, &known);
        stores.insert("alert_kinds".to_owned(), Value::from(kinds));
        let all = ALL_STORE_EVENT_KINDS.map(Value::from).to_vec();
        stores.insert("known_kinds".to_owned(), Value::Array(all));
    }
    data
}
