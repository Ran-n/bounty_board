/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.652406
+ Revised: 	2026/12/23 15:00:25.532055
*/

//! Entering an event: what is sent, and what the answer means.

use super::fake::{FakeApi, body, ok};
use super::{EVENT, TOKEN, account, noticed, played};
use crate::account::AUTH_HEADER;
use bounty_board_core::failures::SourceError;
use bounty_board_entries::{
    Answer, EntryOutcome, EntryResult, Question, QuestionKind, TcgPlusAccountApi,
};
use bounty_board_http::testing::Reply;
use serde_json::{Value, json};

pub(super) fn apply_path() -> String {
    format!("/user/event/apply/{EVENT}")
}

/// The apply body the TCG+ site sends for the real questionnaire, read from its code; TCG+ accepted it live
/// (2026-10-28).
fn apply_answers() -> Value {
    let golden: Value = serde_json::from_str(include_str!("../../../goldens/account.json"))
        .expect("the golden is JSON");
    golden["apply"].clone()
}

#[test]
fn test_register_sends_what_the_site_sends() {
    let api = FakeApi::new();
    api.master();
    api.on("POST", &apply_path(), ok(json!({"team_status": "applied"})));
    let account = account(&api);
    assert_eq!(
        account.register(TOKEN, EVENT, &[]).unwrap(),
        EntryResult::new(EntryOutcome::Registered)
    );
    assert_eq!(
        account.register(TOKEN, EVENT, &[]).unwrap().outcome,
        EntryOutcome::Registered
    );
    let request = api.calls("POST", &apply_path()).pop().unwrap();
    assert_eq!(request.header(AUTH_HEADER), Some(TOKEN));
    assert_eq!(
        body(&request),
        json!({"questionnaire_items": [], "pref_code_for_add_points": null, "app_version": "2.63.1"})
    );
    assert_eq!(api.calls("GET", "/masterdata").len(), 1); // read once
}

#[test]
fn test_register_sends_the_answers_as_the_site_does() {
    let api = FakeApi::new();
    let master = json!({"success": {"master": {"app_version": [{"value": "2.64.1"}]}}});
    api.on("GET", "/masterdata", Reply::new(200, master.to_string()));
    api.on("POST", &apply_path(), ok(json!({"team_status": "applied"})));
    let answers = [
        Answer::new(
            noticed(),
            ["Official Webpage (https://en.onepiece-cardgame.com/beginners/)"],
        ),
        Answer::new(played(), ["Yes"]),
    ];
    let found = account(&api).register(TOKEN, EVENT, &answers).unwrap();
    assert_eq!(found.outcome, EntryOutcome::Registered);
    // sorted by question id
    assert_eq!(
        body(&api.calls("POST", &apply_path()).pop().unwrap()),
        apply_answers()
    );
}

#[test]
fn test_several_ticked_options_go_joined_in_the_order_ticked() {
    let api = FakeApi::new();
    api.master();
    api.on("POST", &apply_path(), ok(json!({"team_status": "applied"})));
    let decks = Question::new(3, QuestionKind::Multiple, "Decks")
        .required()
        .with_options(["Red", "Blue", "Green"]);
    let age = Question::new(12, QuestionKind::Number, "Age");
    let answers = [
        Answer::new(age, ["17"]),
        Answer::new(decks, ["Green", "Red"]),
    ];
    account(&api).register(TOKEN, EVENT, &answers).unwrap();
    let sent = body(&api.calls("POST", &apply_path()).pop().unwrap());
    assert_eq!(
        sent["questionnaire_items"],
        json!([
            {"id": "3", "answer": "Green,Red", "title": "Decks"},
            {"id": "12", "answer": "17", "title": "Age"},
        ])
    );
}

/// What the account makes of an entry TCG+ answers with `reply`.
pub(super) fn entering(reply: Reply) -> EntryResult {
    let api = FakeApi::new();
    api.master();
    api.on("POST", &apply_path(), reply);
    account(&api).register(TOKEN, EVENT, &[]).unwrap()
}

#[test]
fn test_register_on_a_full_event_goes_on_the_waiting_list() {
    let found = entering(ok(json!({"team_status": "alternate winning"})));
    assert_eq!(found.outcome, EntryOutcome::Waitlisted);
}

#[test]
fn test_register_without_an_address() {
    let found = entering(ok(json!({"not_registered_address": true})));
    assert_eq!(found.outcome, EntryOutcome::NeedsAddress);
}

#[test]
fn test_master_data_without_a_version_is_a_layout_error() {
    let api = FakeApi::new();
    api.on("GET", "/masterdata", ok(json!({"master": {}})));
    let error = account(&api).register(TOKEN, EVENT, &[]).unwrap_err();
    assert!(super::is_layout(&error, "app version"), "{error:?}");
}

/// The Python app named the error behind a missing app version (`KeyError('master')`…): so does this one.
#[test]
fn unit_a_missing_app_version_names_its_cause() {
    for (master, cause) in BROKEN_MASTERS {
        let master: Value = serde_json::from_str(master).unwrap();
        let api = FakeApi::new();
        api.on("GET", "/masterdata", ok(master.clone()));
        let error = account(&api).register(TOKEN, EVENT, &[]).unwrap_err();
        let said = format!("TCG+ master data: no app version ({cause})");
        assert!(
            matches!(&error, SourceError::Layout(m) if *m == said),
            "{master}: {error:?}"
        );
    }
}

/// Master data without an app version (its JSON), and the error Python named for each.
const BROKEN_MASTERS: [(&str, &str); 12] = [
    (r#"{}"#, "KeyError('master')"),
    (
        r#"{"master": null}"#,
        r#"TypeError("'NoneType' object is not subscriptable")"#,
    ),
    (
        r#"{"master": []}"#,
        "TypeError('list indices must be integers or slices, not str')",
    ),
    (
        r#"{"master": "x"}"#,
        r#"TypeError("string indices must be integers, not 'str'")"#,
    ),
    (r#"{"master": {"app_version": {}}}"#, "KeyError(0)"),
    (
        r#"{"master": {"app_version": []}}"#,
        "IndexError('list index out of range')",
    ),
    (
        r#"{"master": {"app_version": ""}}"#,
        "IndexError('string index out of range')",
    ),
    (
        r#"{"master": {"app_version": "ab"}}"#,
        r#"TypeError("string indices must be integers, not 'str'")"#,
    ),
    (
        r#"{"master": {"app_version": [5]}}"#,
        r#"TypeError("'int' object is not subscriptable")"#,
    ),
    (
        r#"{"master": {"app_version": [1.5]}}"#,
        r#"TypeError("'float' object is not subscriptable")"#,
    ),
    (
        r#"{"master": {"app_version": [true]}}"#,
        r#"TypeError("'bool' object is not subscriptable")"#,
    ),
    (r#"{"master": {"app_version": [{}]}}"#, "KeyError('value')"),
];

#[test]
fn unit_one_write_goes_out_at_a_time() {
    let api = FakeApi::new();
    api.master();
    let out = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let most = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (now, peak) = (std::sync::Arc::clone(&out), std::sync::Arc::clone(&most));
    api.on_with("POST", &apply_path(), move |_| {
        use std::sync::atomic::Ordering::SeqCst;
        peak.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(50));
        now.fetch_sub(1, SeqCst);
        ok(json!({"team_status": "applied"}))
    });
    let account = std::sync::Arc::new(account(&api));
    let writers: Vec<_> = (0..4)
        .map(|_| {
            let account = std::sync::Arc::clone(&account);
            std::thread::spawn(move || account.register(TOKEN, EVENT, &[]).unwrap())
        })
        .collect();
    for writer in writers {
        assert_eq!(writer.join().unwrap().outcome, EntryOutcome::Registered);
    }
    assert_eq!(most.load(std::sync::atomic::Ordering::SeqCst), 1);
}

/// The first entry after a start read the site's version first, a second call in the second registration opens.
#[test]
fn regression_a_prepared_entry_is_one_call() {
    let api = FakeApi::new();
    api.master();
    api.on("POST", &apply_path(), ok(json!({"team_status": "applied"})));
    let account = account(&api);
    account.prepare().unwrap();
    assert_eq!(api.calls("GET", "/masterdata").len(), 1);
    account.register(TOKEN, EVENT, &[]).unwrap();
    assert_eq!(api.calls("GET", "/masterdata").len(), 1);
}
