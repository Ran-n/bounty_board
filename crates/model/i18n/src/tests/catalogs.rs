/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.247808
+ Revised: 	2026/12/22 14:44:45.791721
*/

//! Every catalog complete and consistent with English, and every text fillable.

use super::{all_languages, bundled_in, capture, others};
use crate::{Translator, fill};
use std::{collections::BTreeSet, path::Path};

/// Placeholder names; `x_lower` counts as `x` (a language may keep the original case).
fn placeholders(text: &str) -> BTreeSet<String> {
    fill::placeholders(text)
        .into_iter()
        .map(|name| {
            name.strip_suffix("_lower")
                .map_or(name.clone(), str::to_owned)
        })
        .collect()
}

#[test]
fn test_every_language_has_exactly_the_english_keys() {
    let translator = Translator::bundled();
    let english: BTreeSet<_> = translator.keys("en").keys().collect();
    for code in others() {
        let other: BTreeSet<_> = translator.keys(code).keys().collect();
        assert_eq!(english.difference(&other).count(), 0, "{code} misses keys");
        assert_eq!(
            other.difference(&english).count(),
            0,
            "{code} has extra keys"
        );
    }
}

#[test]
fn test_translations_only_use_placeholders_the_code_fills() {
    let translator = Translator::bundled();
    let english = translator.keys("en");
    for code in others() {
        for (key, text) in translator.keys(code) {
            let mut extra: BTreeSet<_> = placeholders(text)
                .difference(&placeholders(&english[key]))
                .cloned()
                .collect();
            if key.ends_with(".one") || key.ends_with(".other") {
                extra.remove("count");
            }
            assert!(extra.is_empty(), "{code} {key} uses {extra:?}");
        }
    }
}

#[test]
fn test_translations_keep_every_value_but_the_count_of_a_singular() {
    let translator = Translator::bundled();
    let english = translator.keys("en");
    for code in others() {
        for (key, text) in translator.keys(code) {
            let dropped: BTreeSet<_> = placeholders(&english[key])
                .difference(&placeholders(text))
                .cloned()
                .collect();
            assert!(
                key.ends_with(".one") || dropped.is_empty(),
                "{code} {key} drops {dropped:?}"
            );
        }
    }
}

#[test]
fn test_every_text_fills_without_error() {
    for code in all_languages() {
        let translator = bundled_in(code);
        let ((), logged) = capture::logs(|| {
            for (key, text) in translator.keys(code) {
                let names = fill::placeholders(text);
                let values: Vec<crate::Value<'_>> = names
                    .iter()
                    .map(|name| (name.as_str(), &"x" as _))
                    .collect();
                assert!(!translator.t(key, &values).is_empty(), "{code} {key}");
            }
        });
        assert_eq!(logged, "", "{code}");
    }
}

#[test]
fn test_calendar_names_are_complete() {
    for code in all_languages() {
        let translator = bundled_in(code);
        let count = |key: &str| translator.t(key, &[]).split(',').count();
        assert_eq!(
            (count("date.weekdays"), count("date.weekdays_short")),
            (7, 7),
            "{code}"
        );
        assert_eq!(
            (count("date.months"), count("date.months_short")),
            (12, 12),
            "{code}"
        );
    }
}

#[test]
fn test_missing_key_is_logged_and_shown_as_itself() {
    let translator = Translator::bundled();
    let (text, logged) = capture::logs(|| translator.t("no.such.key", &[]));
    assert_eq!(text, "no.such.key");
    assert!(logged.contains("no.such.key"), "{logged}");
}

#[test]
fn test_missing_plural_falls_back_to_the_key() {
    let translator = Translator::bundled();
    let (text, logged) = capture::logs(|| translator.tn("no.such.plural", 2, &[]));
    assert_eq!(text, "no.such.plural.other");
    assert!(logged.contains("no.such.plural.other"), "{logged}");
}

#[test]
fn test_a_value_the_text_needs_but_did_not_get_is_logged() {
    let translator = Translator::bundled();
    let (text, logged) = capture::logs(|| translator.t("filter.within_km", &[("distance", &5)]));
    assert_eq!(text, "Within {km} km");
    assert!(logged.contains("filter.within_km"), "{logged}");
}

#[test]
fn test_a_missing_catalog_file_is_logged_and_empty() {
    let translator = Translator::from_sources([("en", "{}".to_owned())]);
    let (empty, logged) = capture::logs(|| translator.keys("xx").is_empty());
    assert!(empty);
    assert!(logged.contains("no translation catalog"), "{logged}");
}

#[test]
fn test_a_catalog_that_is_not_json_is_logged_and_empty() {
    let translator = Translator::from_sources([("xx", "{broken".to_owned())]);
    let (empty, logged) = capture::logs(|| translator.keys("xx").is_empty());
    assert!(empty);
    assert!(logged.contains("not valid JSON"), "{logged}");
}

#[test]
fn unit_braces_fill_as_python_str_format_does() {
    use fill::{Unfilled, fill};
    assert_eq!(fill("{{a}} {a}", &[("a", &1)]), Ok("{a} 1".to_owned()));
    assert_eq!(fill("a } b", &[("a", &1)]), Err(Unfilled::StrayBrace));
    assert_eq!(fill("{a", &[("a", &1)]), Err(Unfilled::StrayBrace));
    assert_eq!(
        fill("{b}", &[("a", &1)]),
        Err(Unfilled::Missing("b".to_owned()))
    );
}

/// The keys the Rust code asks for by name (`t("…")`, `t_with("…", …)`) in every crate's sources, its tests left out.
fn keys_asked_for(folder: &Path, found: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(folder).expect("a folder of the workspace") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap_or_default();
        if name == "tests" || name == "tests.rs" || name == "target" {
            continue; // tests ask for keys that aren't there on purpose
        }
        if path.is_dir() {
            keys_asked_for(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let code = std::fs::read_to_string(&path).expect("a source file");
            found.extend(asked_in(&code));
        }
    }
}

/// The text keys `code` names right after `t(` or `t_with(`.
fn asked_in(code: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for call in ["t(", "t_with("] {
        for (at, _) in code.match_indices(call) {
            let before = code[..at].chars().next_back();
            if before.is_some_and(|sign| sign.is_alphanumeric() || sign == '_') {
                continue; // `split(`, `print(`: another function
            }
            let rest = code[at + call.len()..].trim_start();
            let Some(quoted) = rest.strip_prefix('"') else {
                continue; // a key made at run time
            };
            let key = quoted.split('"').next().unwrap_or_default();
            if !key.is_empty()
                && key
                    .chars()
                    .all(|sign| sign.is_ascii_lowercase() || "._0123456789".contains(sign))
            {
                keys.push(key.to_owned());
            }
        }
    }
    keys
}

/// A key the code asks for that no catalog has shows as itself and logs an error: the map's ⓘ asked for the Credits
/// page's title after that page went (2026-12-22).
#[test]
fn regression_every_key_the_code_asks_for_by_name_is_in_the_catalogs() {
    let english = Translator::bundled();
    let english = english.keys("en");
    let mut asked = BTreeSet::new();
    keys_asked_for(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        &mut asked,
    );
    assert!(asked.len() > 100, "the sources were read: {}", asked.len());
    let missing: Vec<&String> = asked
        .iter()
        .filter(|key| {
            ["", ".one", ".other"]
                .iter()
                .all(|end| !english.contains_key(format!("{key}{end}").as_str()))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "asked for but in no catalog: {missing:?}"
    );
}
