/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 20:51:57.941517
+ Revised: 	2026/12/21 21:51:53.942024
*/

//! The parity sign-off's proof that every refusal code `refusals.py` knows reads in each of the app's 7 languages
//! from that language's own catalog (docs/parity.md, "TCG+ refusals"): the codes with the app's own words, the codes
//! that mean an outcome of their own (worded by `entry.outcome.*`), and the texts for a code or a status the app
//! has no words for. A text missing from a catalog would fall back to English, which these tests refuse.

use crate::refusals::{OUTCOMES, OWN, describe_in, status_in};
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::entry_text::outcome_text_in;
use bounty_board_entries::{EntryOutcome, EntryResult};
use bounty_board_i18n::{LANGUAGES, Translator};
use bounty_board_stores::testing::store_event;

fn speaking(language: &str) -> Translator {
    let translator = Translator::bundled();
    translator.choose(language);
    translator
}

/// `key` is in `language`'s own catalog, and, for any language but English, worded apart from English.
fn own_words(translator: &Translator, language: &str, key: &str) {
    let catalog = translator.keys(language);
    assert!(catalog.contains_key(key), "{language} has no {key}");
    if language != "en" {
        assert_ne!(
            catalog.get(key),
            translator.keys("en").get(key),
            "{language} {key} is the English text"
        );
    }
}

#[test]
fn test_every_code_with_the_apps_own_words_is_worded_in_every_language() {
    for (language, _) in LANGUAGES {
        let translator = speaking(language);
        for (code, name) in OWN {
            own_words(&translator, language, &format!("tcg_plus_refusal.{name}"));
            let (text, logged) = logs_at(tracing::Level::DEBUG, || {
                describe_in(&translator, code, &[])
            });
            assert!(
                !text.is_empty() && !text.contains('{'),
                "{language} {code}: {text}"
            );
            assert!(!text.contains(code), "{language} {code} shown bare: {text}");
            assert_eq!(logged, "", "{language} {code}");
        }
    }
}

#[test]
fn test_every_code_with_an_outcome_of_its_own_is_worded_in_every_language() {
    let event = store_event(1);
    for (language, _) in LANGUAGES {
        let translator = speaking(language);
        for (code, outcome) in OUTCOMES {
            let key = format!("entry.outcome.{}", outcome.as_str());
            own_words(&translator, language, &key);
            let result = EntryResult::new(*outcome);
            let (text, logged) = logs_at(tracing::Level::DEBUG, || {
                outcome_text_in(&translator, &result, "ana", &event)
            });
            assert!(!text.trim().is_empty(), "{language} {code}");
            assert!(
                !text.contains('{') && !text.contains(code),
                "{language} {code}: {text}"
            );
            assert_eq!(logged, "", "{language} {code}");
        }
    }
}

#[test]
fn test_a_code_or_status_without_words_is_worded_in_every_language() {
    for (language, _) in LANGUAGES {
        let translator = speaking(language);
        for name in ["unknown", "no_words", "status"] {
            own_words(&translator, language, &format!("tcg_plus_refusal.{name}"));
        }
        let (unknown, _) = logs_at(tracing::Level::DEBUG, || {
            describe_in(&translator, "EVNeverSeen999", &[])
        });
        assert!(unknown.contains("EVNeverSeen999"), "{language}: {unknown}");
        let status = status_in(&translator, 503);
        assert!(
            status.contains("503") && !status.contains('{'),
            "{language}: {status}"
        );
    }
}

#[test]
fn test_every_outcome_a_store_entry_can_end_in_is_worded_in_every_language() {
    let event = store_event(1);
    for (language, _) in LANGUAGES {
        let translator = speaking(language);
        for outcome in EntryOutcome::ALL {
            own_words(
                &translator,
                language,
                &format!("entry.outcome.{}", outcome.as_str()),
            );
            let result = EntryResult::new(outcome);
            let (text, logged) = logs_at(tracing::Level::DEBUG, || {
                outcome_text_in(&translator, &result, "ana", &event)
            });
            assert!(!text.trim().is_empty(), "{language} {outcome:?}");
            assert!(!text.contains('{'), "{language} {outcome:?}: {text}");
            assert_eq!(logged, "", "{language} {outcome:?}");
        }
    }
}
