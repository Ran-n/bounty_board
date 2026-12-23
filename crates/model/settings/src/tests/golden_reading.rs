/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:24:27.372846
+ Revised: 	2026/12/15 13:51:29.865845
*/

//! The goldens of reading a settings file the Python app would read differently or not at all: what each saved
//! file is written back as (a window size as it came), a value of the wrong type (its default, the rest kept), and
//! a part that should be an object and isn't (the file is unreadable).

use super::golden::{GOLDEN, same};
use crate::format::{FormatError, from_bytes, to_text, to_value};
use crate::preferences::Settings;
use bounty_board_core::log_capture::logs_at;
use serde_json::Value;

fn cases(name: &str) -> &'static serde_json::Map<String, Value> {
    GOLDEN[name]
        .as_object()
        .unwrap_or_else(|| panic!("no {name} in the golden"))
}

fn text(case: &Value) -> &str {
    case["text"].as_str().unwrap_or_default()
}

#[test]
fn golden_every_saved_file_is_written_back_as_the_python_app_writes_it() {
    for (name, file) in cases("files") {
        let settings =
            from_bytes(text(file).as_bytes()).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(
            to_text(&settings),
            file["written"].as_str().unwrap_or_default(),
            "{name}"
        );
    }
    let whole = &cases("files")["window_set_whole"]["written"];
    let whole = whole.as_str().unwrap_or_default();
    assert!(
        whole.contains(r#""width": 1400.0,"#) && whole.contains(r#""height": 820,"#),
        "{whole}"
    );
}

#[test]
fn golden_a_value_of_the_wrong_type_takes_its_default_and_the_rest_is_kept() {
    let defaults = to_value(&Settings::default());
    let files = cases("wrong_types");
    assert!(files.len() >= 8);
    for (name, file) in files {
        let (settings, logged) =
            logs_at(tracing::Level::WARN, || from_bytes(text(file).as_bytes()));
        let settings = settings.unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut expected = file["loaded"].clone();
        let bad = file["bad"]
            .as_array()
            .unwrap_or_else(|| panic!("{name}: no bad places"));
        for place in bad.iter().filter_map(Value::as_str) {
            let default = defaults
                .pointer(place)
                .unwrap_or_else(|| panic!("{name}: {place}"));
            let slot = expected
                .pointer_mut(place)
                .unwrap_or_else(|| panic!("{name}: {place}"));
            assert!(
                !same(slot, default),
                "{name}: Python kept the value at {place}"
            );
            *slot = default.clone();
            assert!(
                logged.contains(&format!("{place} holds ")),
                "{name}: {logged}"
            );
        }
        assert_eq!(logged.lines().count(), bad.len(), "{name}: {logged}");
        assert!(
            same(&to_value(&settings), &expected),
            "{name}: {}",
            to_value(&settings)
        );
    }
}

#[test]
fn golden_a_part_that_should_be_an_object_and_is_not_makes_the_file_unreadable() {
    let files = cases("unreadable");
    assert!(files.len() >= 4);
    for (name, file) in files {
        assert_eq!(file["unreadable"], Value::Bool(true), "{name}");
        let error = from_bytes(text(file).as_bytes()).err();
        assert!(
            matches!(error, Some(FormatError::Shape(_))),
            "{name}: {error:?}"
        );
        let words = error.map(|error| error.to_string()).unwrap_or_default();
        assert!(words.contains("expects an object, got "), "{name}: {words}");
    }
}
