/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.854954
+ Revised: 	2026/12/20 01:11:21.934505
*/

//! Ported from `tests/adapters/test_settings_golden.py`: `settings.json` outlives app versions. The current
//! format is pinned by the text the Python app writes for a fixed `Settings`, and files written by 0.12.0 (before
//! the open panels and the map camera were remembered), 0.13.0 (before the Map's list of venues at one spot was
//! remembered), 0.16.1 (before the update check's settings) and 0.18.0 (before the store event types known were
//! saved) still load, their values kept and the newer fields at their defaults. The texts come from the golden
//! (`scripts/goldens/a0.py`), which copies them from the Python tests' files.

use super::disk::{ScriptedDisk, open_on};
use crate::format::{from_bytes, to_file_text, to_text, to_value};
use crate::preferences::Settings;
use crate::python_json::python_json;
use crate::repository::SettingsRepository;
use bounty_board_core::store_event_kinds::ALL_STORE_EVENT_KINDS;
use serde_json::Value;
use std::{fs, sync::LazyLock, time::Duration};

const WAIT: Duration = Duration::from_secs(5);

pub static GOLDEN: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../goldens/settings.json"))
        .unwrap_or_else(|error| panic!("the settings golden isn't JSON: {error}"))
});

fn file_text(version: &str) -> &'static str {
    GOLDEN["files"][version]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no settings file of {version} in the golden"))
}

/// Hand-picked values in every part of the file, the newest fields included.
pub fn fixed() -> Settings {
    let mut s = Settings {
        regions: vec!["Europe".to_owned(), "Asia".to_owned()],
        remind_days_before: 7,
        language: "es".to_owned(),
        close_to_tray: true,
        ..Settings::default()
    };
    let view = &mut s.view;
    view.tab = "map".to_owned();
    view.regionals.expanded = vec![3];
    view.regionals.prizes_open = vec![3, 4];
    view.stores.open_details = vec![41, 42];
    view.stores.history_open = vec![41];
    view.products.picked_picture = "https://example.test/products/op18-2.webp".to_owned();
    (
        view.map.center_latitude,
        view.map.center_longitude,
        view.map.zoom,
    ) = (Some(41.15), Some(-8.61), Some(9.5));
    view.map.selected = Some(3);
    (view.map.shared_events, view.map.shared_stores) = (vec![3, 5], vec![41]);
    view.alerts.open = vec![7];
    (s.updates.check, s.updates.skipped) = (false, "0.17.0".to_owned());
    s
}

/// Loads a golden file's text through a repository on a scratch folder.
fn loaded(version: &str) -> (Settings, String) {
    let folder = tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"));
    let path = folder.path().join("settings.json");
    fs::write(&path, file_text(version)).unwrap_or_else(|error| panic!("{error}"));
    let repo = open_on(&path, ScriptedDisk::busy_for(0));
    ((*repo.current()).clone(), repo.load_error())
}

/// JSON values equal as Python compares them: `1180 == 1180.0`.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, value)| y.get(key).is_some_and(|other| same(value, other)))
        }
        _ => a == b,
    }
}

/// The Python suite's checked-in golden file, while the Python app is in the repository.
const PYTHON_GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../tests/adapters/golden/settings_current.json"
);

/// A file's text as Python's `read_text(encoding="utf-8")` reads it: strict UTF-8, universal newlines.
fn python_read_text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| panic!("{PYTHON_GOLDEN} isn't UTF-8: {error}"))
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

#[test]
fn test_the_saved_format_is_the_golden_one() {
    assert_eq!(
        to_text(&fixed()),
        GOLDEN["written"].as_str().unwrap_or_default()
    );
    // As the Python test: `json.dumps(to_dict(fixed), indent=2) + "\n"` is the checked-in file, byte for byte.
    match fs::read(PYTHON_GOLDEN) {
        Ok(bytes) => assert_eq!(format!("{}\n", to_text(&fixed())), python_read_text(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!(
                "{PYTHON_GOLDEN} is gone with the Python app: compared with the regenerated golden only"
            );
        }
        Err(error) => panic!("{PYTHON_GOLDEN}: {error}"),
    }
}

#[test]
fn test_the_golden_file_loads_back_into_the_same_settings() {
    let written = GOLDEN["written"].as_str().unwrap_or_default();
    let back = from_bytes(written.as_bytes()).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(back, fixed());
    let (current, error) = loaded("current");
    assert!(current == fixed() && error.is_empty(), "{error}");
}

#[test]
fn test_what_the_repository_writes_is_the_golden_format() {
    let folder = tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"));
    let path = folder.path().join("settings.json");
    let repo = open_on(&path, ScriptedDisk::busy_for(0));
    let fixed = fixed();
    repo.update(&mut |s| *s = fixed.clone())
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(repo.flush(WAIT));
    let bytes = fs::read(&path).unwrap_or_default();
    // Byte for byte what the Python app writes on this system: its text, in text mode's line endings.
    let golden_text = GOLDEN["written"].as_str().unwrap_or_default();
    assert_eq!(
        String::from_utf8_lossy(&bytes),
        golden_text.replace('\n', crate::format::NEWLINE)
    );
    assert_eq!(
        bytes,
        to_file_text(&fixed, crate::format::NEWLINE).into_bytes()
    );
    let written: Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let golden: Value = serde_json::from_str(file_text("current")).unwrap_or_default();
    assert!(same(&written, &golden), "{written}");
    repo.close();
}

#[test]
fn test_a_file_written_by_0_12_0_keeps_its_values_and_defaults_the_rest() {
    let (s, error) = loaded("0.12.0");
    assert!(error.is_empty(), "{error}");
    assert!(
        s.regions == ["Europe", "Asia"]
            && s.remind_days_before == 7
            && s.language == "es"
            && s.close_to_tray
    );
    assert!(s.view.tab == "stores" && s.view.stores.open_details == [41, 42]);
    assert!(
        s.view.regionals.expanded.is_empty()
            && s.view.alerts.open.is_empty()
            && s.view.map.zoom.is_none()
    );
}

#[test]
fn test_a_file_written_by_0_13_0_keeps_its_values_and_defaults_the_rest() {
    let (s, error) = loaded("0.13.0");
    assert!(error.is_empty(), "{error}");
    assert!(
        s.view.map.selected == Some(3) && s.view.map.zoom == Some(9.5) && s.view.alerts.open == [7]
    );
    assert!(s.view.map.shared_events.is_empty() && s.view.map.shared_stores.is_empty());
}

#[test]
fn test_a_file_written_by_0_16_1_checks_for_updates_and_skips_nothing() {
    let (s, error) = loaded("0.16.1");
    assert!(
        error.is_empty() && s.view.tab == "map" && s.view.alerts.open == [7],
        "{error}"
    );
    assert!(s.updates.check && s.updates.skipped.is_empty());
}

#[test]
fn test_a_file_written_by_0_18_0_alerts_for_heroines_battle_as_it_did_under_other() {
    let (s, error) = loaded("0.18.0");
    assert!(
        error.is_empty() && s.language == "es" && s.updates.skipped == "0.17.0",
        "{error}"
    );
    assert!(
        s.stores.alert_kinds.iter().any(|k| k == "Heroines Battle")
            && s.stores.kind_alerts("Heroines Battle")
    );
    assert_eq!(s.stores.known_kinds, ALL_STORE_EVENT_KINDS);
}

#[test]
fn golden_every_saved_file_loads_as_the_python_app_loads_it() {
    let files = GOLDEN["files"]
        .as_object()
        .unwrap_or_else(|| panic!("no files in the golden"));
    assert!(files.len() >= 9);
    for (name, file) in files {
        let text = file["text"].as_str().unwrap_or_default();
        let settings =
            from_bytes(text.as_bytes()).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(
            same(&to_value(&settings), &file["loaded"]),
            "{name}: {}",
            to_value(&settings)
        );
    }
    assert!(same(&to_value(&Settings::default()), &GOLDEN["defaults"]));
}

#[test]
fn golden_text_is_written_as_python_writes_it() {
    let home = from_bytes(file_text("unicode_home").as_bytes())
        .unwrap_or_else(|error| panic!("{error}"))
        .home;
    let text = python_json(&home);
    assert!(
        text.contains(r#""label": "A Coru\u00f1a \u2014 \u6771\u4eac""#),
        "{text}"
    );
}

#[test]
fn golden_floats_are_written_as_python_writes_them() {
    let floats = GOLDEN["floats"]
        .as_array()
        .unwrap_or_else(|| panic!("no floats in the golden"));
    assert!(floats.len() >= 600);
    for case in floats {
        let value = f64::from_bits(case[0].as_u64().unwrap_or_else(|| panic!("bits: {case}")));
        assert_eq!(
            bounty_board_core::python::repr::float_json(value),
            case[1].as_str().unwrap_or_default(),
            "{value:e}"
        );
    }
}

#[test]
fn unit_floats_json_cannot_hold_are_written_as_python_writes_them() {
    use bounty_board_core::python::repr::float_json;
    assert_eq!(float_json(f64::NAN), "NaN");
    assert_eq!(float_json(f64::INFINITY), "Infinity");
    assert_eq!(float_json(f64::NEG_INFINITY), "-Infinity");
    assert_eq!(python_json(&[1.5_f64, -0.0]), "[\n  1.5,\n  -0.0\n]");
    assert_eq!(
        python_json("\u{7f}\u{1f600}\n\""),
        r#""\u007f\ud83d\ude00\n\"""#
    );
}
