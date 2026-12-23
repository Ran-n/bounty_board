/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:50.871692
+ Revised: 	2026/12/23 07:59:07.605837
*/

//! A forge's answer about its latest release, read as the Python app read GitHub's (`adapters/github_releases.py`):
//! the tag as a version, the page, and every asset by name; anything else is a layout the app doesn't understand.

use bounty_board_core::python::{
    json::{as_text, python_str, read_json_bytes},
    values::{Unreadable as Refused, by_text_key, not_iterable, truthy},
};
use bounty_board_update::{
    Release, Version,
    names::{Build, TARGET, checksum_name, signature_name},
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
    let Value::Object(fields) = object else {
        return Err(by_text_key(object).name_and_text());
    };
    fields
        .get(name)
        .ok_or_else(|| Refused::key(name).name_and_text())
}

/// The items a list-like field holds, as `body.get(name) or []` iterates them: a list's items, nothing for an
/// empty or missing value, and for a mapping or text nothing that is an object (their keys and letters are
/// skipped); a number can't be iterated.
pub(crate) fn items(value: Option<&Value>) -> Result<Vec<&Value>, Unreadable> {
    match value.filter(|value| truthy(value)) {
        None | Some(Value::Object(_)) => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items.iter().collect()),
        Some(text) if as_text(text).is_some() => Ok(Vec::new()),
        Some(other) => Err(not_iterable(other).name_and_text()),
    }
}

/// The JSON of an answer; Python's `JSONDecodeError` or `UnicodeDecodeError` when it isn't JSON.
pub(crate) fn json(body: &[u8]) -> Result<Value, Unreadable> {
    read_json_bytes(body).map_err(|refused| refused.to_string())
}

/// The version a tag names (`v1.2.3`); Python's `ValueError` when it names none.
pub(crate) fn version(tag: &Value) -> Result<Version, Unreadable> {
    parse_version(&python_str(tag)).map_err(|error| format!("ValueError: {error}"))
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
    /// The release, with this system's `build` of its own version, its checksum and its signature, when it carries
    /// them.
    pub fn release(&self, build: Build) -> Release {
        let binary = build.asset(&self.version, TARGET);
        let mut release = Release::bare(self.version.clone(), &self.page);
        release.build = build;
        release.checksum_url = address(&self.assets, &checksum_name(&binary));
        release.signature_url = address(&self.assets, &signature_name(&binary));
        release.binary_url = address(&self.assets, &binary);
        release
    }
}
