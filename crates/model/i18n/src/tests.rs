/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.135457
+ Revised: 	2026/12/22 15:32:31.493330
*/

//! Ported from `tests/i18n/test_i18n.py`, case by case: catalogs complete and consistent in every language, plural
//! rules, date patterns, language choice and the fallbacks. Each test builds its own [`Translator`], so the
//! language one chooses never reaches another running beside it.

mod capture;
mod catalogs;
mod formatting;
mod paths;

use crate::{DEFAULT, LANGUAGES, Translator};
use jiff::civil::{DateTime, date};

fn bundled_in(code: &str) -> Translator {
    let translator = Translator::bundled();
    translator.choose(code);
    translator
}

fn others() -> Vec<&'static str> {
    LANGUAGES
        .iter()
        .map(|(code, _)| *code)
        .filter(|code| *code != DEFAULT)
        .collect()
}

fn all_languages() -> Vec<&'static str> {
    LANGUAGES.iter().map(|(code, _)| *code).collect()
}

fn saturday() -> DateTime {
    date(2026, 10, 3).at(9, 5, 0, 0)
}

#[test]
fn test_locale_tags_resolve_to_a_supported_language() {
    let cases = [
        (Some("es_ES"), "es"),
        (Some("gl-ES"), "gl"),
        (Some("ja"), "ja"),
        (Some("de_AT.UTF-8"), "de"),
        (Some("pt_BR"), "en"),
        (Some(""), "en"),
        (None, "en"),
    ];
    for (tag, code) in cases {
        assert_eq!(crate::resolve(tag), code, "{tag:?}");
    }
}

#[test]
fn test_system_choice_follows_the_configured_system_language() {
    let translator = Translator::bundled();
    assert_eq!(translator.configure(Some("fr_FR")), "fr");
    assert_eq!(translator.choose(crate::SYSTEM), "fr");
    assert_eq!(translator.language(), "fr");
    assert_eq!(translator.choose("it"), "it");
    assert_eq!(translator.system_language(), "fr");
    assert_eq!(translator.choose("xx"), "en");
}

#[test]
fn test_language_names_are_written_in_each_language() {
    let name = |code| {
        LANGUAGES
            .iter()
            .find(|(known, _)| *known == code)
            .map(|(_, name)| *name)
    };
    assert_eq!(name("es"), Some("Español"));
    assert_eq!(name("ja"), Some("日本語"));
}

#[test]
fn test_text_in_the_chosen_language_with_values() {
    let translator = bundled_in("es");
    assert_eq!(translator.t("tab.tournaments", &[]), "Torneos");
    assert_eq!(
        translator.t("filter.within_km", &[("km", &100)]),
        "A menos de 100 km"
    );
}

#[test]
fn test_plural_forms_follow_each_language() {
    let cases = [
        ("en", 1, "1 tournament"),
        ("en", 0, "0 tournaments"),
        ("es", 2, "2 torneos"),
        ("fr", 0, "0 tournoi"),
        ("fr", 1, "1 tournoi"),
        ("fr", 2, "2 tournois"),
        ("ja", 1, "1件の大会"),
    ];
    for (code, count, text) in cases {
        assert_eq!(
            bundled_in(code).tn("count.tournaments", count, &[]),
            text,
            "{code} {count}"
        );
    }
}

#[test]
fn test_labels_translate_known_values_and_keep_unknown_ones() {
    let translator = bundled_in("de");
    assert_eq!(translator.label("region", "Europe"), "Europa");
    assert_eq!(translator.label("region", "Atlantis"), "Atlantis");
}

#[test]
fn test_a_text_missing_from_the_chosen_language_falls_back_to_english() {
    let translator = Translator::from_sources([
        ("en", r#"{"only": {"english": "English text"}}"#.to_owned()),
        ("es", "{}".to_owned()),
    ]);
    translator.choose("es");
    let (text, logged) = capture::logs(|| translator.t("only.english", &[]));
    assert_eq!(text, "English text");
    assert_eq!(logged, "");
}

#[test]
fn test_the_bundled_catalogs_are_the_python_apps_byte_for_byte() {
    // The locale files are kept byte for byte while the Python app lives beside the rewrite (plan: Layout).
    let python = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../src/bounty_board/i18n/locales");
    if !python.is_dir() {
        return; // the Python app is gone after 1.0: nothing left to match
    }
    for (code, json) in crate::catalog::BUNDLED {
        let theirs =
            std::fs::read(python.join(format!("{code}.json"))).expect("the Python catalog");
        assert!(
            theirs == json.as_bytes(),
            "{code}.json differs from the Python app's"
        );
    }
}

mod edges;
