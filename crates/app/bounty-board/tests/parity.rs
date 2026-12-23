/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:30:21.226854
+ Revised: 	2026/12/23 04:18:07.871354
*/

//! `docs/parity.md` holds what it claims (docs/rust-rewrite.md, "Parity checklist"): every test it names exists in
//! `crates/`, every line of the user guide's checklist is ticked with its evidence, and its tables leave out no alert
//! kind, no TCG+ refusal code and no setting. A kind, a code or a setting added to the app fails here until the sign-off
//! names its evidence.

use bounty_board_alerts::AlertKind;
use bounty_board_settings::{Settings, format::to_value};
use bounty_board_tcg_plus::refusals::{OUTCOMES, OWN};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The test types' prefixes (`scripts/rust_port.py`'s at tag `v1.0.0`, and the opt-in runs').
const PREFIXES: [&str; 12] = [
    "test_",
    "unit_",
    "regression_",
    "lifecycle_",
    "entry_point_",
    "property_",
    "rendered_",
    "golden_",
    "live_",
    "release_",
    "real_",
    "docs_",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn parity() -> String {
    std::fs::read_to_string(root().join("docs/parity.md")).expect("docs/parity.md")
}

/// Every `.rs` file under `folder`, `target` folders left out.
fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder)
        .expect("a readable folder")
        .flatten()
    {
        let path = entry.path();
        if path.is_dir() && entry.file_name() != "target" {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// Every function name in `crates/`.
fn functions() -> BTreeSet<String> {
    let mut files = Vec::new();
    sources(&root().join("crates"), &mut files);
    let mut names = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a readable source");
        for (at, _) in text.match_indices("fn ") {
            let name: String = text[at + 3..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            names.insert(name);
        }
    }
    names
}

/// The words between backticks in `text`.
fn quoted(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

/// The settings' keys, nested ones as `alerts.changes`, the remembered UI state (`view`) left out.
fn setting_keys() -> Vec<String> {
    fn walk(prefix: &str, value: &Value, keys: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                for (name, field) in fields {
                    let key = if prefix.is_empty() {
                        name.clone()
                    } else {
                        format!("{prefix}.{name}")
                    };
                    walk(&key, field, keys);
                }
            }
            _ => keys.push(prefix.to_owned()),
        }
    }
    let mut value = to_value(&Settings::default());
    value.as_object_mut().expect("an object").remove("view");
    let mut keys = Vec::new();
    walk("", &value, &mut keys);
    keys
}

/// A table row whose first cell is `key` in backticks.
fn has_row(text: &str, key: &str) -> bool {
    text.contains(&format!("| `{key}` |"))
}

#[test]
fn test_every_test_the_parity_sign_off_names_exists() {
    let (text, names, keys) = (parity(), functions(), setting_keys());
    let missing: Vec<&str> = quoted(&text)
        .into_iter()
        .filter(|word| PREFIXES.iter().any(|prefix| word.starts_with(prefix)))
        .filter(|word| {
            word.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
        .filter(|word| !keys.iter().any(|key| key == word) && !names.contains(*word))
        .collect();
    assert!(
        missing.is_empty(),
        "named in docs/parity.md but not in crates/: {missing:?}"
    );
}

#[test]
fn test_every_line_of_the_user_guide_is_ticked_with_its_evidence() {
    let text = parity();
    let (_, rest) = text
        .split_once("<!-- generated: checklist -->")
        .expect("the checklist");
    let (checklist, _) = rest
        .split_once("<!-- end generated: checklist -->")
        .expect("its end");
    let lines: Vec<&str> = checklist
        .lines()
        .filter(|line| line.starts_with("- ["))
        .collect();
    assert!(lines.len() > 100, "{} lines", lines.len());
    for line in lines {
        assert!(
            line.starts_with("- [x] ") && line.contains(" ⇒ "),
            "not ticked with evidence: {line}"
        );
    }
}

#[test]
fn test_every_alert_kind_has_its_row_on_every_channel() {
    let text = parity();
    for kind in AlertKind::ALL {
        let name = kind.value();
        let row = text
            .lines()
            .find(|line| line.starts_with(&format!("| `{name}` |")));
        let row = row.unwrap_or_else(|| panic!("no row for the alert kind {name}"));
        for channel in ["windows", "email", "telegram"] {
            assert!(
                row.contains(&format!("`test_{name}_alert_reaches_{channel}`")),
                "{row}"
            );
        }
    }
}

#[test]
fn test_every_tcg_plus_refusal_code_has_its_row() {
    let text = parity();
    let codes = OWN
        .iter()
        .map(|(code, _)| *code)
        .chain(OUTCOMES.iter().map(|(code, _)| *code));
    let missing: Vec<&str> = codes.filter(|code| !has_row(&text, code)).collect();
    assert!(missing.is_empty(), "codes with no row: {missing:?}");
}

#[test]
fn test_every_setting_has_its_row() {
    let text = parity();
    let missing: Vec<String> = setting_keys()
        .into_iter()
        .filter(|key| !has_row(&text, key))
        .collect();
    assert!(missing.is_empty(), "settings with no row: {missing:?}");
}
