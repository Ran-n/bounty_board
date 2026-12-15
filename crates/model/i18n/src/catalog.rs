/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.982963
+ Revised: 	2026/12/15 10:34:29.130315
*/

//! One language's catalog: its JSON file read once and flattened to dotted keys.

use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Every key of one language with its text.
pub type Catalog = BTreeMap<String, String>;

/// The JSON files the app ships, by language code: the same bytes as the Python app's.
pub const BUNDLED: [(&str, &str); 7] = [
    ("en", include_str!("../locales/en.json")),
    ("es", include_str!("../locales/es.json")),
    ("gl", include_str!("../locales/gl.json")),
    ("fr", include_str!("../locales/fr.json")),
    ("de", include_str!("../locales/de.json")),
    ("it", include_str!("../locales/it.json")),
    ("ja", include_str!("../locales/ja.json")),
];

/// The catalog written in `json`; empty, and logged, when it isn't a JSON object.
pub fn parse(code: &str, json: &str) -> Catalog {
    match serde_json::from_str::<Value>(json) {
        Ok(Value::Object(object)) => {
            let mut catalog = Catalog::new();
            flatten(&object, "", &mut catalog);
            catalog
        }
        Ok(_) => {
            tracing::error!(target: "bounty_board::i18n", code, "translation catalog is not a JSON object");
            Catalog::new()
        }
        Err(error) => {
            tracing::error!(target: "bounty_board::i18n", code, %error, "translation catalog is not valid JSON");
            Catalog::new()
        }
    }
}

fn flatten(object: &Map<String, Value>, prefix: &str, out: &mut Catalog) {
    for (name, value) in object {
        let key = format!("{prefix}{name}");
        match value {
            Value::Object(inner) => flatten(inner, &format!("{key}."), out),
            Value::String(text) => {
                out.insert(key, text.clone());
            }
            other => {
                out.insert(key, other.to_string());
            }
        }
    }
}
