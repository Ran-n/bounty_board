/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.132163
+ Revised: 	2026/12/16 03:56:13.472370
*/

//! The small pieces the use case tests pass by: the names the database and catalogs keep, an error's cause, the
//! saved account's damaged forms, and the dispatcher as the automatic entries' alert sink.

use super::world::Wired;
use crate::{
    AlertSink, Dropped, EntryError, EntryOutcome, EntryResult, QuestionKind, Required, RuleScope,
    SignInWindowError,
};
use bounty_board_alerts::{DispatchSetup, Dispatcher};
use bounty_board_core::failures::{SecretVaultError, SourceError};
use bounty_board_core::store::StoreError;
use bounty_board_core::testing::{FakeClock, start};
use bounty_board_events::testing::MemoryUow;
use bounty_board_settings::SecretVault;
use bounty_board_settings::ports::{tcg_plus_account, tcg_plus_token};
use bounty_board_settings::testing::FakeSettings;
use std::sync::Arc;

#[test]
fn unit_every_outcome_is_named_as_the_python_enum() {
    for outcome in EntryOutcome::ALL {
        let name = outcome.as_str();
        assert!(
            !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "{name}"
        );
        assert_eq!(outcome.to_string(), name);
        assert_eq!(EntryResult::from(outcome), EntryResult::new(outcome));
    }
    assert_eq!(EntryOutcome::AlreadyEntered.as_str(), "already_entered");
}

#[test]
fn unit_question_kinds_name_themselves_and_say_which_are_choices() {
    let kinds = [
        QuestionKind::Text,
        QuestionKind::Number,
        QuestionKind::Single,
        QuestionKind::Multiple,
    ];
    let named: Vec<(&str, bool)> = kinds.iter().map(|k| (k.as_str(), k.is_choice())).collect();
    assert_eq!(
        named,
        [
            ("text", false),
            ("number", false),
            ("single", true),
            ("multiple", true)
        ]
    );
    assert_eq!(Required::from(true), Required::Yes);
    assert_eq!(Required::from(false), Required::No);
}

#[test]
fn unit_dropped_arms_and_rule_scopes_keep_the_python_values() {
    let dropped = [
        Dropped::Started,
        Dropped::TooLate,
        Dropped::Removed,
        Dropped::Cancelled,
    ];
    let names: Vec<&str> = dropped.iter().map(|d| d.as_str()).collect();
    assert_eq!(names, ["started", "too_late", "removed", "cancelled"]);
    for scope in RuleScope::ALL {
        assert_eq!(RuleScope::parse(scope.as_str()), Some(scope));
    }
    assert_eq!(RuleScope::parse("everywhere"), None);
}

#[test]
fn unit_an_entry_error_gives_its_cause() {
    let errors = [
        EntryError::from(SourceError::Unreachable("offline".to_owned())),
        EntryError::from(SecretVaultError("locked".to_owned())),
        EntryError::from(StoreError::Failed("disk full".to_owned())),
        EntryError::from(SignInWindowError("no WebView2".to_owned())),
        EntryError::AccountTaken(2),
    ];
    let causes: Vec<String> = errors.iter().map(|e| e.cause().to_string()).collect();
    let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert_eq!(causes, shown);
    assert_eq!(causes[4], "TCG+ account already used by player 2");
}

/// The account a damaged saved entry gives (`stored` as kept in the vault).
fn read_back(stored: &str) -> (String, String) {
    let w = Wired::new();
    w.vault.set(&tcg_plus_token(w.ran), "token-1").unwrap();
    w.vault.set(&tcg_plus_account(w.ran), stored).unwrap();
    let account = w.entries.accounts().unwrap().remove(&w.ran).unwrap();
    (account.player_name, account.account_id)
}

#[test]
fn unit_a_saved_account_reads_as_python_str_would() {
    let empty = (String::new(), String::new());
    assert_eq!(read_back(""), empty);
    assert_eq!(read_back("not json"), empty);
    assert_eq!(read_back(r#"{"name": null, "id": false}"#), empty);
    assert_eq!(read_back(r#"{"name": 0, "id": 0.0}"#), empty);
    assert_eq!(read_back(r#"{"name": [], "id": {}}"#), empty);
    let odd = (String::from("True"), String::from("12"));
    assert_eq!(read_back(r#"{"name": true, "id": 12}"#), odd);
    let listed = (String::from("[1]"), String::from(r#"{"a":1}"#));
    assert_eq!(read_back(r#"{"name": [1], "id": {"a": 1}}"#), listed);
}

#[test]
fn unit_the_dispatcher_is_an_alert_sink() {
    let dispatcher = Dispatcher::new(
        MemoryUow::new(bounty_board_alerts::testing::AlertsState::default()),
        DispatchSetup {
            notifiers: Vec::new(),
            settings: Arc::new(FakeSettings::new(bounty_board_settings::Settings::default())),
            clock: Arc::new(FakeClock::new(start())),
            fallback_link: String::new(),
        },
    );
    let sink: &dyn AlertSink = &dispatcher;
    sink.dispatch(Vec::new()).unwrap();
}

#[test]
fn unit_the_store_entries_answer_the_alerts_entry_lookup() {
    let w = Wired::signed_in();
    assert!(w.entries.refresh(None));
    let lookup: &dyn bounty_board_alerts::EntryLookup = &*w.entries;
    assert_eq!(lookup.entered(w.ran, 5), Some(false));
    assert_eq!(lookup.entered(w.ana, 5), None);
}

#[test]
fn unit_a_held_window_waits_for_its_signal() {
    let w = Wired::new();
    let hold = bounty_board_core::stop::StopSignal::new();
    hold.set();
    w.window.with(|s| s.hold = Some(hold));
    let account = w.entries.sign_in_with_window(w.ran, None).unwrap();
    assert_eq!(account.map(|a| a.player_name).as_deref(), Some("Ran"));
}

/// A start the language can't write is shown as stored, and why is logged.
#[test]
fn unit_an_entry_date_that_cant_be_written_is_shown_as_stored() {
    let event = bounty_board_stores::testing::store_event(5);
    let error = std::io::Error::other("date style needs a time of day");
    let (shown, logged) =
        bounty_board_core::log_capture::logs(|| crate::entry_text::unwritten(&event, &error));
    assert_eq!(shown, event.starts_at.datetime().to_string());
    assert!(
        logged.contains("the entry date can't be written: date style needs a time of day"),
        "{logged}"
    );
}
