/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.579058
+ Revised: 	2026/12/20 01:12:04.406934
*/

//! TCG+ refusals in words. TCG+ refuses with message codes (`EVEventAppliedUser002`, `penaltyUserMessage`); none
//! is ever shown as it is:
//!
//! - a code that means an outcome the app already knows ([`OUTCOMES`]) becomes that outcome: already entered,
//!   closed, cancelled, a step on the site;
//! - the codes a player meets entering or cancelling have the app's own words in every language ([`OWN`],
//!   `tcg_plus_refusal.*` in the catalogs);
//! - any other code takes TCG+'s own text, from the catalog its website ships (`messages/<language>.json`, read
//!   from the site's script with `scripts/tcg_plus_messages.py`), when TCG+ has it in the language in use
//!   ([`TCG_PLUS_LANGUAGES`]); its `{{ name }}` and `%s` placeholders are filled from the values TCG+ sends beside
//!   the code;
//! - in a language TCG+ has no text in, it reads "TCG+ turned this down for a reason the app has no words for
//!   yet", never another language's text; TCG+'s English is logged;
//! - a code in no catalog reads "a reason the app doesn't know yet", with the code; both are logged as warnings so
//!   the code can be given words.

mod fill;

pub use fill::fill;

use bounty_board_core::python::repr::quoted;
use bounty_board_entries::EntryOutcome;
use bounty_board_i18n::Translator;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The log target of the refusals.
const TARGET: &str = "bounty_board::tcg_plus::refusals";

/// Codes that mean an outcome of their own.
pub const OUTCOMES: &[(&str, EntryOutcome)] = &[
    ("EVEventAppliedUser001", EntryOutcome::AlreadyEntered),
    ("ECEventApply002", EntryOutcome::AlreadyEntered),
    ("ECEventApply003", EntryOutcome::AlreadyEntered),
    ("EVEventAppliedUser002", EntryOutcome::TimeClash),
    ("EVAppliableEvent001", EntryOutcome::Closed),
    ("ECEventApply006", EntryOutcome::Closed),
    ("ECEventApply019", EntryOutcome::Closed),
    ("ECEventOnTheDayReception003", EntryOutcome::EventCancelled),
    ("ESUserAgree001", EntryOutcome::NeedsSite),
    ("ESUserAgree002", EntryOutcome::NeedsSite),
    ("ECEventApply016", EntryOutcome::NeedsSite),
    ("ECEventApply031", EntryOutcome::NeedsSite),
    ("ECEventApply033", EntryOutcome::NeedsSite),
    ("EVUserCheckinCode002", EntryOutcome::NotEntered),
    ("ECEventApply013", EntryOutcome::NeedsSite),
];

/// Codes a player meets entering or cancelling, to their `tcg_plus_refusal.*` text.
pub const OWN: &[(&str, &str)] = &[
    ("penaltyUserMessage", "suspended"),
    ("ECEventOnTheDayReception005", "suspended"),
    ("ECEventApply024", "suspended"),
    ("ECEventApply015", "account_closed"),
    ("EVAgeLowerLimit001", "age"),
    ("ECEventApply011", "full"),
    ("ECEventOnTheDayReception002", "full"),
    ("ECEventOnTheDayReception004", "ended"),
    ("ECEventApply004", "series_limit"),
    ("ECEventApply005", "series_limit"),
    ("ECEventSeries001", "series_limit"),
    ("EVEventClass003", "series_limit"),
    ("ECEventApply025", "monthly_limit"),
    ("ECEventApply023", "ask_store"),
    ("ECEventApply014", "deck"),
    ("ECEventApply032", "deck"),
    ("ECEventApply017", "face_review"),
    ("ECEventApply018", "face_rejected"),
    ("ESEventAppply001", "try_later"),
    ("ECEventCancel001", "no_cancel"),
    ("EEEventCancel002", "no_cancel"),
    ("EEEventCancel001", "too_late_to_cancel"),
    ("EFEventCancelType001", "too_late_to_cancel"),
    ("EVPreQuestionnaire001", "answers_missing"),
    ("EVQuestionnaireFilledIn004", "answers_missing"),
    ("EVQuestionnaireFilledIn005", "answers_missing"),
    ("ECEventApply034", "answers_missing"),
    ("EEEventQuestionnaireResult003", "answers_missing"),
    ("EVQuestionnaireFilledIn002", "answer_too_long"),
    ("EVQuestionnaireFilledIn008", "answer_too_long"),
    ("EEEventQuestionnaireResult004", "answer_too_long"),
    ("EVQuestionnaireFilledIn006", "answer_number"),
    ("EVQuestionnaireFilledIn001", "questions_closed"),
    ("ECEventQuestionnaire002", "questions_closed"),
    ("ECEventQuestionnaire003", "questions_closed"),
    ("ECEventApply027", "judge"),
    ("ECEventApply012", "not_accepted"),
    ("errAlertMessage", "not_accepted"),
    ("requestNotAllowedMessage", "not_allowed"),
    ("forbiddenErrorMessage", "not_allowed"),
    ("unauthorizedErrorMessage", "not_allowed"),
    ("unexpectedAccessMessage", "not_allowed"),
    ("notFoundMessage", "not_found"),
    ("requestIsConflictMessage", "try_later"),
    ("requestTimeoutMessage", "try_later"),
    ("requestFailedMessage", "server"),
    ("serverErrorMessage", "server"),
    ("internalServerErrorMessage", "server"),
    ("programErrorMessage", "server"),
    ("unknownErrorMessage", "server"),
];

/// The app's languages TCG+ has a usable catalog in (its Spanish one is half English).
pub const TCG_PLUS_LANGUAGES: [&str; 3] = ["en", "fr", "ja"];

/// The catalogs TCG+'s website ships, as the app ships them.
const SHIPPED: [(&str, &str); 3] = [
    ("en", include_str!("../messages/en.json")),
    ("fr", include_str!("../messages/fr.json")),
    ("ja", include_str!("../messages/ja.json")),
];

/// The values TCG+ sends beside a code, in the order it sent them.
pub type Values = [(String, Value)];

/// The outcome the first code with one means; `None` when none has one.
pub fn outcome<S: AsRef<str>>(codes: &[S]) -> Option<EntryOutcome> {
    codes.iter().find_map(|code| outcome_of(code.as_ref()))
}

fn outcome_of(code: &str) -> Option<EntryOutcome> {
    OUTCOMES
        .iter()
        .find(|(known, _)| *known == code)
        .map(|(_, outcome)| *outcome)
}

/// The app's own text name for a code (`full` for `ECEventApply011`).
pub fn own(code: &str) -> Option<&'static str> {
    OWN.iter()
        .find(|(known, _)| *known == code)
        .map(|(_, name)| *name)
}

/// The code in words, in `translator`'s language (see the module's note).
pub fn describe_in(translator: &Translator, code: &str, values: &Values) -> String {
    if let Some(name) = own(code) {
        return translator.t(&format!("tcg_plus_refusal.{name}"), &[]);
    }
    let language = translator.language();
    if let Some(text) = catalog(language).get(code) {
        return fill(text, values);
    }
    let Some(english) = catalog(bounty_board_i18n::DEFAULT).get(code) else {
        tracing::warn!(target: TARGET, "TCG+ refusal code {} has no text; shown as unknown", quoted(code));
        return translator.t("tcg_plus_refusal.unknown", &[("code", &code)]);
    };
    tracing::warn!(
        target: TARGET,
        "TCG+ refusal {} has no {language} text (TCG+: {}); shown without words",
        quoted(code),
        quoted(english)
    );
    translator.t("tcg_plus_refusal.no_words", &[("code", &code)])
}

/// An error answer that names no reason at all.
pub fn status_in(translator: &Translator, status: u16) -> String {
    translator.t("tcg_plus_refusal.status", &[("status", &status)])
}

/// TCG+'s catalog in `code` (empty for a language it has none in).
pub fn catalog(code: &str) -> &'static HashMap<String, String> {
    static READ: OnceLock<Vec<(&'static str, HashMap<String, String>)>> = OnceLock::new();
    static NONE: OnceLock<HashMap<String, String>> = OnceLock::new();
    let read = READ.get_or_init(|| {
        SHIPPED
            .iter()
            .map(|(code, text)| (*code, catalog_from(code, text)))
            .collect()
    });
    read.iter()
        .find(|(known, _)| *known == code)
        .map_or_else(|| NONE.get_or_init(HashMap::new), |(_, catalog)| catalog)
}

/// A catalog's text read; empty, with an error logged, when it can't be read.
pub fn catalog_from(code: &str, text: &str) -> HashMap<String, String> {
    match serde_json::from_str::<HashMap<String, String>>(text) {
        Ok(catalog) => catalog,
        Err(error) => {
            tracing::error!(target: TARGET, "TCG+ message catalog {} unreadable: {error}", quoted(code));
            HashMap::new()
        }
    }
}
