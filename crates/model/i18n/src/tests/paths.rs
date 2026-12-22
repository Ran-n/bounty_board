/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:32:25.667510
+ Revised: 	2026/12/22 16:05:45.334221
*/

//! Every "Settings → …" path a message gives names a section or channel by the label Settings shows in that
//! language, so a user can follow it.

use super::all_languages;
use crate::Translator;

const ARROW: &str = " → ";

/// The labels the Settings tab shows in `code`: each section's title and each notification channel's name.
fn settings_labels(translator: &Translator, code: &str) -> Vec<String> {
    let catalog = translator.keys(code);
    let channels =
        ["toast", "email", "telegram"].map(|channel| format!("settings.channels.{channel}"));
    catalog
        .iter()
        .filter(|(key, _)| {
            let section_title = key.starts_with("settings.")
                && key.ends_with(".title")
                && key.matches('.').count() == 2;
            section_title || channels.contains(key)
        })
        .map(|(_, text)| text.clone())
        .collect()
}

/// What follows each "<Settings> → " in `text`.
fn settings_paths<'a>(text: &'a str, settings: &str) -> Vec<&'a str> {
    let opening = format!("{settings}{ARROW}");
    text.match_indices(&opening)
        .map(|(at, _)| &text[at + opening.len()..])
        .collect()
}

#[test]
fn regression_every_settings_path_names_a_label_settings_shows_in_that_language() {
    let translator = Translator::bundled();
    let mut checked = 0;
    for code in all_languages() {
        let settings = translator.keys(code)["tab.settings"].clone();
        let labels = settings_labels(&translator, code);
        assert!(labels.len() > 5, "{code}: {labels:?}");
        for (key, text) in translator.keys(code) {
            for path in settings_paths(text, &settings) {
                checked += 1;
                assert!(
                    labels.iter().any(|label| path.starts_with(label.as_str())),
                    "{code} {key}: \"{settings}{ARROW}{path}\" names no Settings label of {code} ({labels:?})"
                );
            }
        }
    }
    assert!(checked >= 7 * 8, "the paths were found ({checked})");
}

#[test]
fn regression_the_email_hint_names_the_channel_as_settings_shows_it() {
    let translator = Translator::bundled();
    for code in all_languages() {
        let email = &translator.keys(code)["settings.channels.email"];
        let hint = &translator.keys(code)["players.hint.alert_email"];
        assert!(
            hint.contains(email.as_str()),
            "{code}: {hint:?} doesn't name {email:?}"
        );
    }
}

#[test]
fn regression_every_language_starts_its_settings_paths_with_its_own_settings_label() {
    // A path whose first step isn't the tab as that language names it would escape the test above.
    let translator = Translator::bundled();
    let count = |code: &str| {
        let settings = translator.keys(code)["tab.settings"].clone();
        let catalog = translator.keys(code);
        catalog
            .iter()
            .filter(|(_, text)| !settings_paths(text, &settings).is_empty())
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>()
    };
    let english = count("en");
    for code in all_languages() {
        assert_eq!(
            count(code),
            english,
            "{code}: the messages with a Settings path"
        );
    }
}
