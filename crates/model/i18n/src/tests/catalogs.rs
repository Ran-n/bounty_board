/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.247808
+ Revised: 	2026/12/15 10:34:29.383577
*/

//! Every catalog complete and consistent with English, and every text fillable.

use super::{all_languages, bundled_in, capture, others};
use crate::{Translator, fill};
use std::collections::BTreeSet;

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
