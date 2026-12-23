/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.603674
+ Revised: 	2026/12/20 01:12:05.443042
*/

//! Withdrawing an entry, by the right ID only, and the entry list.

use super::fake::{FakeApi, body, ok, refused};
use super::{EVENT, TOKEN, account};
use crate::TcgPlusAccounts;
use crate::account::CANCEL_REASON;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::{EntryOutcome, EntryResult, TcgPlusAccountApi};
use bounty_board_http::testing::{Gate, Reply};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tracing::field::{Field, Visit};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};

const TOO_LATE: &str = "The event has already begun, so the entry can't be cancelled any more.";
const NO_CANCEL: &str = "This event doesn't let players cancel their own entry. Ask the store.";

fn withdraw_path(id: i64) -> String {
    format!("/user/{id}/register")
}

fn no_route() -> Reply {
    refused(
        404,
        json!({"exception": [{"message": "No routes found for \"/api/user/x/register\"."}]}),
    )
}

fn too_late() -> Reply {
    refused(400, json!({"validations": {"event": ["EEEventCancel001"]}}))
}

#[test]
fn test_a_cancel_tcg_plus_finds_no_entry_for_is_not_entered() {
    let api = FakeApi::new();
    api.entries(json!([]));
    let error = json!({"validations": {"event": ["EVUserCheckinCode002"]}});
    api.on("DELETE", &withdraw_path(EVENT), refused(400, error));
    assert_eq!(
        account(&api).cancel(TOKEN, EVENT).unwrap(),
        EntryResult::new(EntryOutcome::NotEntered)
    );
}

#[test]
fn test_cancel_withdraws_the_entry() {
    let api = FakeApi::new();
    api.entries(json!([]));
    api.on("DELETE", &withdraw_path(EVENT), ok(json!({})));
    assert_eq!(
        account(&api).cancel(TOKEN, EVENT).unwrap(),
        EntryResult::new(EntryOutcome::Cancelled)
    );
    let sent = api.calls("DELETE", &withdraw_path(EVENT)).pop().unwrap();
    assert_eq!(body(&sent), json!({"cancel_reason": CANCEL_REASON}));
}

#[test]
fn test_cancel_refused() {
    let api = FakeApi::new();
    api.entries(json!([]));
    api.on("DELETE", &withdraw_path(EVENT), too_late());
    let found = account(&api).cancel(TOKEN, EVENT).unwrap();
    assert_eq!(
        found,
        EntryResult::with_detail(EntryOutcome::Refused, TOO_LATE)
    );
}

/// The event's ID used to be tried first, before the entry list was read to check it against other entries.
#[test]
fn regression_cancel_tries_the_entry_id_before_the_event_id() {
    let api = FakeApi::new();
    api.on("DELETE", &withdraw_path(555), ok(json!({})));
    api.on("DELETE", &withdraw_path(EVENT), ok(json!({})));
    api.entries(json!([{"id": 555, "event_id": EVENT}, {"id": 556, "event_id": 9}]));
    assert_eq!(
        account(&api).cancel(TOKEN, EVENT).unwrap(),
        EntryResult::new(EntryOutcome::Cancelled)
    );
    let sent = api.calls("DELETE", &withdraw_path(555)).pop().unwrap();
    assert_eq!(body(&sent), json!({"cancel_reason": CANCEL_REASON}));
    assert!(api.calls("DELETE", &withdraw_path(EVENT)).is_empty());
}

#[test]
fn test_cancel_with_no_route_for_the_entry_id_falls_back_to_the_event_id() {
    let api = FakeApi::new();
    api.on("DELETE", &withdraw_path(555), no_route());
    api.on("DELETE", &withdraw_path(EVENT), ok(json!({})));
    api.entries(json!([{"id": 555, "event_id": EVENT}]));
    assert_eq!(
        account(&api).cancel(TOKEN, EVENT).unwrap(),
        EntryResult::new(EntryOutcome::Cancelled)
    );
    assert!(!api.calls("DELETE", &withdraw_path(EVENT)).is_empty());
}

#[test]
fn test_cancel_uses_the_event_id_when_the_entry_list_does_not_show_the_event() {
    let api = FakeApi::new();
    api.on("DELETE", &withdraw_path(EVENT), ok(json!({})));
    api.entries(json!([{"id": 556, "event_id": 9}]));
    assert_eq!(
        account(&api).cancel(TOKEN, EVENT).unwrap(),
        EntryResult::new(EntryOutcome::Cancelled)
    );
    assert_eq!(api.calls("DELETE", &withdraw_path(EVENT)).len(), 1);
}

/// The event's ID was sent to the withdraw route unchecked, so it could withdraw another entry with that ID.
#[test]
fn regression_cancel_never_uses_the_event_id_that_is_another_entrys_own_id() {
    let api = FakeApi::new();
    api.on_withdraws(ok(json!({})));
    api.entries(json!([{"id": EVENT, "event_id": 77}]));
    let (found, logged) = logs_at(tracing::Level::WARN, || {
        account(&api).cancel(TOKEN, EVENT).unwrap()
    });
    assert_eq!(found, EntryResult::new(EntryOutcome::CancelOnSite));
    assert!(api.withdraws().is_empty());
    assert!(logged.contains("entry ID of another entry"), "{logged}");
}

/// The entry list is read before every cancel; when that read failed, the cancel raised and never sent the
/// withdraw by the event's ID that would have worked.
#[test]
fn regression_cancel_withdraws_by_the_event_id_when_the_entry_list_cannot_be_read() {
    let listings = [
        ("firewall", Reply::new(403, "<html>blocked</html>")),
        ("rate-limit", Reply::new(429, "slow down")),
        ("layout", ok(json!({"events": "nope"}))),
    ];
    for (name, listing) in listings {
        let api = FakeApi::new();
        api.on("GET", "/user/my/event", listing);
        api.on("DELETE", &withdraw_path(EVENT), ok(json!({})));
        let (found, logged) = logs_at(tracing::Level::DEBUG, || {
            account(&api).cancel(TOKEN, EVENT).unwrap()
        });
        assert_eq!(found, EntryResult::new(EntryOutcome::Cancelled), "{name}");
        assert_eq!(
            api.calls("DELETE", &withdraw_path(EVENT)).len(),
            1,
            "{name}"
        );
        assert!(
            super::logged_at(&logged, "WARN", "entry list unreadable"),
            "{name}: {logged}"
        );
    }
    withdrawn_after_a_refused_entry_list();
}

/// The "network" case: every try of the entry list is refused (TCG+'s port is closed, Python's `ConnectError`);
/// the port opens only once the account has given up on the list, so the withdraw by the event's ID reaches it.
fn withdrawn_after_a_refused_entry_list() {
    let api = FakeApi::refusing();
    api.on(
        "GET",
        "/user/my/event",
        ok(json!({"events": [], "total": 0})),
    );
    api.on("DELETE", &withdraw_path(EVENT), ok(json!({})));
    let opener = OpensOnWarning {
        gate: api.gate(),
        text: "entry list unreadable",
        warned: Arc::default(),
    };
    let warned = Arc::clone(&opener.warned);
    let client = bounty_board_http::Client::new(&bounty_board_http::Route::Direct)
        .expect("a client")
        .with_pause(|_| ());
    let account = TcgPlusAccounts::at(client, &api.url("/api"), super::english());
    let subscriber = tracing_subscriber::registry().with(opener);
    let found = tracing::subscriber::with_default(subscriber, || {
        account
            .with_timeout(super::QUICK)
            .cancel(TOKEN, EVENT)
            .unwrap()
    });
    assert_eq!(found, EntryResult::new(EntryOutcome::Cancelled), "network");
    assert!(api.calls("GET", "/user/my/event").is_empty(), "network");
    assert_eq!(
        api.calls("DELETE", &withdraw_path(EVENT)).len(),
        1,
        "network"
    );
    assert!(warned.load(Ordering::SeqCst), "network: no warning");
}

/// Opens `gate` at the first warning whose message holds `text`, and notes that it saw one.
struct OpensOnWarning {
    gate: Arc<Gate>,
    text: &'static str,
    warned: Arc<AtomicBool>,
}

impl<S: tracing::Subscriber> Layer<S> for OpensOnWarning {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        let mut message = Message(String::new());
        event.record(&mut message);
        if *event.metadata().level() == tracing::Level::WARN && message.0.contains(self.text) {
            self.warned.store(true, Ordering::SeqCst);
            self.gate.open();
        }
    }
}

/// An event's message, as written.
struct Message(String);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }
}

#[test]
fn test_cancel_still_reports_a_refusal_when_the_entry_list_cannot_be_read() {
    let api = FakeApi::new();
    api.on("GET", "/user/my/event", Reply::new(403, "blocked"));
    api.on("DELETE", &withdraw_path(EVENT), too_late());
    let found = account(&api).cancel(TOKEN, EVENT).unwrap();
    assert_eq!(
        found,
        EntryResult::with_detail(EntryOutcome::Refused, TOO_LATE)
    );
}

#[test]
fn test_cancel_signed_out_while_reading_the_entry_list_is_raised() {
    let api = FakeApi::new();
    api.on("GET", "/user/my/event", Reply::new(401, ""));
    api.on("DELETE", &withdraw_path(EVENT), ok(json!({})));
    assert!(matches!(
        account(&api).cancel(TOKEN, EVENT),
        Err(SourceError::SignedOut(_))
    ));
    assert!(api.withdraws().is_empty());
}

#[test]
fn test_cancel_with_no_route_for_any_id_sends_the_user_to_the_site() {
    let api = FakeApi::new();
    api.on_withdraws(no_route());
    api.entries(json!([{"id": 555, "event_id": EVENT}]));
    assert_eq!(
        account(&api).cancel(TOKEN, EVENT).unwrap(),
        EntryResult::new(EntryOutcome::CancelOnSite)
    );
}

#[test]
fn test_cancel_with_no_entry_on_the_list_sends_the_user_to_the_site() {
    let api = FakeApi::new();
    api.on_withdraws(no_route());
    api.entries(json!([{"id": EVENT}]));
    assert_eq!(
        account(&api).cancel(TOKEN, EVENT).unwrap(),
        EntryResult::new(EntryOutcome::CancelOnSite)
    );
    assert_eq!(api.withdraws().len(), 1);
}

#[test]
fn test_cancel_never_uses_an_entry_id_that_is_another_entered_event() {
    let api = FakeApi::new();
    api.on_withdraws(no_route());
    api.entries(json!([{"id": 9, "event_id": EVENT}, {"id": 9}]));
    assert_eq!(
        account(&api).cancel(TOKEN, EVENT).unwrap(),
        EntryResult::new(EntryOutcome::CancelOnSite)
    );
    let paths: Vec<String> = api
        .withdraws()
        .iter()
        .map(|seen| seen.path().to_owned())
        .collect();
    assert_eq!(paths, [format!("/api/user/{EVENT}/register")]);
}

#[test]
fn test_cancel_refused_by_the_entry_id_is_reported() {
    let api = FakeApi::new();
    api.on("DELETE", &withdraw_path(555), too_late());
    api.entries(json!([{"id": 555, "event_id": EVENT}]));
    let found = account(&api).cancel(TOKEN, EVENT).unwrap();
    assert_eq!(
        found,
        EntryResult::with_detail(EntryOutcome::Refused, TOO_LATE)
    );
}

#[test]
fn test_cancel_asks_for_the_api_version_the_withdraw_route_exists_in() {
    let api = FakeApi::new();
    api.entries(json!([]));
    api.on("DELETE", &withdraw_path(EVENT), Reply::new(204, ""));
    // TCG+ answers a withdraw with no body
    assert_eq!(
        account(&api).cancel(TOKEN, EVENT).unwrap(),
        EntryResult::new(EntryOutcome::Cancelled)
    );
    let sent = api.calls("DELETE", &withdraw_path(EVENT)).pop().unwrap();
    assert_eq!(sent.header("x-accept-version"), Some("v1"));
}

#[test]
fn test_an_empty_answer_other_than_no_content_is_a_refusal() {
    let api = FakeApi::new();
    api.entries(json!([]));
    api.on("DELETE", &withdraw_path(EVENT), Reply::new(500, ""));
    let said = "TCG+ answered with an error and gave no reason (HTTP 500). Try again in a while.";
    let found = account(&api).cancel(TOKEN, EVENT).unwrap();
    assert_eq!(found, EntryResult::with_detail(EntryOutcome::Refused, said));
}

#[test]
fn test_a_404_naming_a_field_is_a_refusal_not_a_missing_route() {
    let api = FakeApi::new();
    let error = json!({"validations": {"event": ["ECEventCancel001"]}});
    api.on("DELETE", &withdraw_path(EVENT), refused(404, error));
    api.entries(json!([]));
    let found = account(&api).cancel(TOKEN, EVENT).unwrap();
    assert_eq!(
        found,
        EntryResult::with_detail(EntryOutcome::Refused, NO_CANCEL)
    );
}
