/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.875257
+ Revised: 	2026/12/16 03:56:15.228473
*/

//! TCG+ refusal codes in words: the app's own texts, TCG+'s catalog in the language in use, and never a bare
//! code.

use crate::refusals::{
    OUTCOMES, OWN, TCG_PLUS_LANGUAGES, catalog, catalog_from, describe_in, outcome, own,
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_i18n::{LANGUAGES, Translator};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn speaking(language: &str) -> Translator {
    let translator = Translator::bundled();
    translator.choose(language);
    translator
}

fn values(fields: &Value) -> Vec<(String, Value)> {
    fields
        .as_object()
        .map(|fields| fields.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default()
}

#[test]
fn test_tcg_plus_catalogs_ship_with_the_app() {
    for code in TCG_PLUS_LANGUAGES {
        let catalog = catalog(code);
        assert!(catalog.len() > 1000, "{code}");
        assert!(!catalog["EVEventAppliedUser002"].is_empty(), "{code}");
    }
}

#[test]
fn test_every_code_the_app_handles_is_one_tcg_plus_has() {
    let known: BTreeSet<&String> = catalog("en").keys().chain(catalog("ja").keys()).collect();
    for (code, _) in OUTCOMES
        .iter()
        .map(|(c, o)| (*c, o.as_str()))
        .chain(OWN.iter().copied())
    {
        assert!(known.contains(&code.to_owned()), "{code}");
    }
}

#[test]
fn test_the_apps_own_texts_exist() {
    let english = speaking("en");
    let names: BTreeSet<&str> = OWN
        .iter()
        .map(|(_, name)| *name)
        .chain(["unknown", "status"])
        .collect();
    for name in names {
        assert!(
            english
                .keys("en")
                .contains_key(&format!("tcg_plus_refusal.{name}")),
            "{name}"
        );
    }
}

#[test]
fn test_no_code_has_both_an_outcome_and_a_text() {
    for (code, _) in OUTCOMES {
        assert_eq!(own(code), None, "{code}");
    }
}

#[test]
fn test_tcg_plus_texts_show_only_in_the_language_in_use() {
    let cases = [
        ("en", "The capacity must be 8 or less."),
        ("fr", "La capacité doit être inférieure ou égale à 8."),
        // TCG+'s is half English
        (
            "es",
            "TCG+ lo ha rechazado por un motivo para el que la aplicación aún no tiene texto",
        ),
        // TCG+ has no Galician
        (
            "gl",
            "TCG+ rexeitouno por un motivo para o que a aplicación aínda non ten texto",
        ),
    ];
    for (language, text) in cases {
        let found = describe_in(
            &speaking(language),
            "EVEventClass021",
            &values(&json!({"max": 8})),
        );
        assert!(found.starts_with(text), "{language}: {found}");
    }
}

#[test]
fn test_a_text_tcg_plus_has_only_in_english_is_logged_not_shown() {
    let german = speaking("de");
    let (text, logged) = logs_at(tracing::Level::WARN, || {
        describe_in(&german, "EVEventClass021", &values(&json!({"max": 8})))
    });
    assert!(
        text.ends_with("(TCG+-Code EVEventClass021).") && !text.contains("capacity"),
        "{text}"
    );
    assert!(
        logged.contains("no de text (TCG+: 'The capacity must be %s or less.')"),
        "{logged}"
    );
}

#[test]
fn test_the_apps_own_texts_follow_the_language_in_use() {
    assert_eq!(
        describe_in(&speaking("gl"), "ECEventApply011", &[]),
        "O evento está completo."
    );
}

#[test]
fn test_an_unknown_code_is_named_never_shown_bare() {
    let (text, logged) = logs_at(tracing::Level::WARN, || {
        describe_in(&speaking("en"), "EVSomethingNew001", &[])
    });
    assert_eq!(
        text,
        "TCG+ gave a reason the app doesn't know yet (TCG+ code EVSomethingNew001)."
    );
    assert!(
        logged.contains("'EVSomethingNew001' has no text"),
        "{logged}"
    );
}

#[test]
fn test_only_the_first_outcome_counts() {
    let codes = ["brandNew", "EVEventAppliedUser002", "EVEventAppliedUser001"];
    let first = OUTCOMES
        .iter()
        .find(|(code, _)| *code == "EVEventAppliedUser002")
        .map(|(_, o)| *o);
    assert_eq!(outcome(&codes), first);
    assert_eq!(outcome(&["brandNew"]), None);
}

#[test]
fn test_an_unreadable_catalog_is_logged_and_read_as_empty() {
    let (catalog, logged) = logs_at(tracing::Level::ERROR, || catalog_from("en", "{not json"));
    assert!(catalog.is_empty());
    assert!(logged.contains("catalog 'en' unreadable"), "{logged}");
}

/// The text Python's `json.dumps(catalog, ensure_ascii=False, indent=1)` writes, with its final line break.
fn as_the_script_writes(catalog: &Map<String, Value>) -> String {
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut writer = serde_json::Serializer::with_formatter(&mut out, formatter);
    serde::Serialize::serialize(catalog, &mut writer).expect("a catalog is JSON");
    String::from_utf8(out).expect("UTF-8") + "\n"
}

#[test]
fn test_the_shipped_catalogs_are_what_the_script_writes() {
    let shipped = [
        include_str!("../../messages/en.json"),
        include_str!("../../messages/fr.json"),
        include_str!("../../messages/ja.json"),
    ];
    for text in shipped {
        // the crate's map keeps the file's order (serde_json's preserve_order): the keys are checked as read
        let catalog: Map<String, Value> = serde_json::from_str(text).expect("a catalog is JSON");
        assert_eq!(as_the_script_writes(&catalog), text);
        let keys: Vec<&String> = catalog.keys().collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted);
        assert!(
            catalog
                .values()
                .all(|v| v.as_str().is_some_and(|s| !s.is_empty()))
        );
    }
}

#[test]
fn test_every_code_with_the_apps_words_reads_in_every_language() {
    for (language, _) in LANGUAGES {
        let translator = speaking(language);
        let (_, logged) = logs_at(tracing::Level::DEBUG, || {
            for (code, name) in OWN {
                let text = describe_in(&translator, code, &[]);
                assert_eq!(
                    text,
                    translator.t(&format!("tcg_plus_refusal.{name}"), &[]),
                    "{language} {code}"
                );
                assert!(!text.contains('{'), "{language} {code}");
            }
        });
        assert!(!logged.contains("translation"), "{language}: {logged}");
    }
}
