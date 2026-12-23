/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.801729
+ Revised: 	2026/12/20 01:12:08.384390
*/

//! Entries TCG+ refuses: codes with an outcome of their own, and the others in words.

use super::entering::{apply_path, entering};
use super::fake::{FakeApi, refused};
use super::{EVENT, TOKEN, account, played};
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::{Answer, EntryOutcome, EntryResult, TcgPlusAccountApi};
use serde_json::json;

#[test]
fn test_answers_tcg_plus_refuses_are_put_in_its_words() {
    let api = FakeApi::new();
    api.master();
    let error = json!({"validations": {"questionnaire_items": ["questionnaireRequired"]}});
    api.on("POST", &apply_path(), refused(400, error));
    let result = account(&api)
        .register(TOKEN, EVENT, &[Answer::new(played(), ["Yes"])])
        .unwrap();
    // TCG+'s reason, in words
    assert!(result.outcome == EntryOutcome::Refused && !result.detail.is_empty());
}

#[test]
fn test_new_terms_need_the_site() {
    let found = entering(refused(
        400,
        json!({"validations": {"term_of_use": ["agreeTermOfUse"]}}),
    ));
    assert_eq!(found.outcome, EntryOutcome::NeedsSite);
}

#[test]
fn test_codes_with_an_outcome_of_their_own_become_it() {
    let cases = [
        (
            json!({"validations": {"event": ["EVEventAppliedUser002|{\"n\": 1}"]}}),
            EntryOutcome::TimeClash,
        ),
        (
            json!({"alert": "EVEventAppliedUser002"}),
            EntryOutcome::TimeClash,
        ),
        (
            json!({"exception": [{"message": "EVEventAppliedUser001"}]}),
            EntryOutcome::AlreadyEntered,
        ),
        (
            json!({"validations": {"event": ["EVAppliableEvent001"]}}),
            EntryOutcome::Closed,
        ),
        (
            json!({"validations": {"event": ["ECEventOnTheDayReception003"]}}),
            EntryOutcome::EventCancelled,
        ),
        (
            json!({"validations": {"user": ["ESUserAgree001"]}}),
            EntryOutcome::NeedsSite,
        ),
    ];
    for (error, outcome) in cases {
        assert_eq!(
            entering(refused(400, error.clone())),
            EntryResult::new(outcome),
            "{error}"
        );
    }
}

/// TCG+'s refusal (as JSON text) and the words it is put in.
const OTHER_REFUSALS: [(&str, &str); 13] = [
    (
        r#"{"alert": "penaltyUserMessage"}"#,
        "The account is suspended on TCG+ as a penalty",
    ),
    (
        r#"{"exception": [{"message": "ECEventApply011"}]}"#,
        "The event is full.",
    ),
    (
        r#"{"validations": {"event": ["EVEventClass021|{\"max\": 32}"]}}"#,
        "The capacity must be 32 or less.",
    ),
    (
        r#"{"validations": {"event": ["EEEvent022|{\"limit\": 3}"]}}"#,
        "under 3 characters",
    ),
    (
        r#"{"validations": {"event": ["EEEvent022"]}}"#,
        "under … characters",
    ),
    (
        r#"{"validations": {"event": ["EVEventClass021|not json"]}}"#,
        "The capacity must be … or less.",
    ),
    (
        r#"{"validations": {"event": ["brandNewCode"]}}"#,
        "a reason the app doesn't know yet (TCG+ code brandNewCode)",
    ),
    (
        r#"{"validations": {"some_field": []}}"#,
        "(TCG+ code some_field)",
    ),
    (r#"{"message": "noSpacesCode"}"#, "(TCG+ code noSpacesCode)"),
    (
        r#"{"message": "Server says no"}"#,
        "gave no reason (HTTP 409)",
    ),
    (
        r#"{"exception": [{"message": "No routes found for \"/x\"."}]}"#,
        "gave no reason (HTTP 409)",
    ),
    (
        r#"{"alert": "errAlertMessage"}"#,
        "TCG+ didn't accept what the app sent for this event.",
    ),
    ("{}", "gave no reason (HTTP 409)"),
];

#[test]
fn test_other_refusals_are_put_in_words() {
    for (error, detail) in OTHER_REFUSALS {
        let error: serde_json::Value = serde_json::from_str(error).expect("JSON");
        let result = entering(refused(409, error.clone()));
        assert_eq!(result.outcome, EntryOutcome::Refused, "{error}");
        assert!(result.detail.contains(detail), "{error}: {}", result.detail);
    }
}

#[test]
fn test_two_codes_read_as_one_text_each_once() {
    let error = json!({"validations": {
        "a": ["ECEventApply011", "ECEventOnTheDayReception002"],
        "b": ["ECEventApply025"],
    }});
    assert_eq!(
        entering(refused(400, error)).detail,
        "The event is full. The account has reached TCG+'s limit of entries for this month."
    );
}

/// Regression: the refusal's fields were walked in alphabetical order in crate-only builds (serde_json without
/// `preserve_order`), so the first code with an outcome was not TCG+'s first, as Python's dict order makes it.
#[test]
fn regression_refusal_codes_are_read_in_the_order_tcg_plus_sent_them() {
    let body = r#"{"error": {"code": 400, "validations": {"z": ["EVAppliableEvent001"], "a": ["EVEventAppliedUser002"]}}}"#;
    let found = entering(bounty_board_http::testing::Reply::new(400, body));
    assert_eq!(found, EntryResult::new(EntryOutcome::Closed));
    let body = r#"{"error": {"code": 400, "validations": {"z": ["ECEventApply025"], "a": ["ECEventApply011"]}}}"#;
    assert_eq!(
        entering(bounty_board_http::testing::Reply::new(400, body)).detail,
        "The account has reached TCG+'s limit of entries for this month. The event is full."
    );
}

#[test]
fn test_tcg_plus_sentences_are_logged_never_shown() {
    let error = json!({"exception": [{"message": "No routes found for \"/x\"."}], "alert": "ECEventApply011"});
    let (result, logged) = logs_at(tracing::Level::WARN, || entering(refused(400, error)));
    assert_eq!(
        result,
        EntryResult::with_detail(EntryOutcome::Refused, "The event is full.")
    );
    assert!(
        logged.contains("No routes found for \"/x\".") && !logged.contains("has no text"),
        "{logged}"
    );
}

#[test]
fn test_an_unknown_code_is_logged_to_be_added() {
    let (_, logged) = logs_at(tracing::Level::WARN, || {
        entering(refused(400, json!({"alert": "brandNewCode"})))
    });
    assert!(
        logged.contains("TCG+ refusal code 'brandNewCode' has no text"),
        "{logged}"
    );
}
