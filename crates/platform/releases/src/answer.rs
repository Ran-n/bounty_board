/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:50.871692
+ Revised: 	2026/12/16 00:37:09.455579
*/

//! A forge's answer about its latest release, read as the Python app read GitHub's (`adapters/github_releases.py`):
//! the tag as a version, the page, and every asset by name; anything else is a layout the app doesn't understand.

/// `value` as Python's `str()` writes it.
pub(crate) use bounty_board_update::python_text::python_str as text;
use bounty_board_update::{
    Release, Version,
    names::{TARGET, asset_name, checksum_name, signature_name},
    parse_version,
};
use serde_json::Value;

/// What a forge said about its latest release, before this system's files are picked from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub version: Version,
    pub page: String,
    /// Every asset as `(name, address)`, in the order given.
    pub assets: Vec<(String, String)>,
}

/// Why an answer can't be read, in the words of the Python app's error where it has one (`KeyError: 'tag_name'`).
pub type Unreadable = String;

/// The field `name` of `object`: `KeyError` when it lacks one, `TypeError` when it isn't an object.
pub(crate) fn field<'a>(object: &'a Value, name: &str) -> Result<&'a Value, Unreadable> {
    match object {
        Value::Object(fields) => fields
            .get(name)
            .ok_or_else(|| format!("KeyError: '{name}'")),
        Value::Array(_) => {
            Err("TypeError: list indices must be integers or slices, not str".to_owned())
        }
        other => Err(format!(
            "TypeError: '{}' object is not subscriptable",
            kind(other)
        )),
    }
}

/// The Python type name of a JSON value.
pub(crate) fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(number) if number.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// The items a list-like field holds, as `body.get(name) or []` iterates them: a list's items, nothing for an
/// empty or missing value, and for a mapping or text nothing that is an object (their keys and letters are
/// skipped); a number can't be iterated.
pub(crate) fn items(value: Option<&Value>) -> Result<Vec<&Value>, Unreadable> {
    match value {
        Some(Value::Array(items)) => Ok(items.iter().collect()),
        None | Some(Value::Null | Value::Bool(false) | Value::Object(_) | Value::String(_)) => {
            Ok(Vec::new())
        }
        Some(Value::Number(number)) if number.as_f64() == Some(0.0) => Ok(Vec::new()),
        Some(other) => Err(format!(
            "TypeError: '{}' object is not iterable",
            kind(other)
        )),
    }
}

/// The JSON of an answer; Python's `ValueError` when it isn't JSON.
pub(crate) fn json(body: &[u8]) -> Result<Value, Unreadable> {
    serde_json::from_slice(body).map_err(|error| format!("JSONDecodeError: {error}"))
}

/// The version a tag names (`v1.2.3`); Python's `ValueError` when it names none.
pub(crate) fn version(tag: &Value) -> Result<Version, Unreadable> {
    parse_version(&text(tag)).map_err(|error| format!("ValueError: {error}"))
}

/// The address of the asset named `name` (the last one so named, as a Python dict keeps it).
fn address(assets: &[(String, String)], name: &str) -> Option<String> {
    assets
        .iter()
        .rev()
        .find(|(asset, _)| asset == name)
        .map(|(_, url)| url.clone())
}

impl Answer {
    /// The release, with this system's portable build of its own version, its checksum and its signature, when
    /// it carries them.
    pub fn release(&self) -> Release {
        let binary = asset_name(&self.version, TARGET);
        let mut release = Release::bare(self.version.clone(), &self.page);
        release.checksum_url = address(&self.assets, &checksum_name(&binary));
        release.signature_url = address(&self.assets, &signature_name(&binary));
        release.binary_url = address(&self.assets, &binary);
        release
    }
}
