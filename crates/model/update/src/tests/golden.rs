/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.696000
+ Revised: 	2026/12/16 00:48:14.454653
*/

//! The version reading held to the Python app's (`goldens/versions.json`, from `domain/updates.py`), and Python's
//! `str()` of JSON values (`goldens/python_str.json`).

use crate::{
    python_text::python_str,
    version::{parse_version, version_or_none},
};
use serde_json::Value;

#[test]
fn golden_versions_read_as_the_python_app_reads_them() {
    let golden: Value = serde_json::from_str(include_str!("../../goldens/versions.json")).unwrap();
    for case in golden.as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let read = version_or_none(text).map(|version| version.to_string());
        let expected = case["version"].as_str().map(str::to_owned);
        assert_eq!(read, expected, "{text:?}");
        let error = parse_version(text).err().map(|error| error.to_string());
        assert_eq!(error.as_deref(), case["error"].as_str(), "{text:?}");
    }
}

#[test]
fn golden_json_values_are_written_as_pythons_str_writes_them() {
    let golden: Value =
        serde_json::from_str(include_str!("../../goldens/python_str.json")).unwrap();
    let cases = golden.as_array().unwrap();
    assert!(cases.len() > 20);
    for case in cases {
        let json = case["json"].as_str().unwrap();
        let value: Value = serde_json::from_str(json).unwrap();
        assert_eq!(python_str(&value), case["str"].as_str().unwrap(), "{json}");
    }
}
