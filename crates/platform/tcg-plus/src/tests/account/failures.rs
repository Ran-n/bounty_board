/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.701662
+ Revised: 	2026/12/16 04:26:14.617372
*/

//! Answers that aren't what TCG+ sends, no answer at all, and the retries of reads (never of writes).

use super::fake::{FakeApi, json_reply, ok, refused, too_slow};
use super::{EVENT, TOKEN, account, account_on, is_layout};
use crate::test_server::Reply;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::TcgPlusAccountApi;
use serde_json::json;
use std::sync::PoisonError;

const RENEW: &str = "/user/register/refresh_token";

fn renewing(reply: Reply) -> Result<String, SourceError> {
    let api = FakeApi::new();
    api.on("GET", RENEW, reply);
    account(&api).renew(TOKEN)
}

#[test]
fn test_network_failure_is_a_source_error() {
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/api", closed.local_addr().unwrap());
    drop(closed);
    let client = bounty_board_http::Client::new(&bounty_board_http::Route::Direct)
        .unwrap()
        .with_pause(|_| ());
    let account = crate::TcgPlusAccounts::at(client, &address, super::english());
    let error = account.renew(TOKEN).unwrap_err();
    // the kind of failure, then its words (Python's `ConnectError: …`, in the HTTP client's own names)
    assert!(
        matches!(&error, SourceError::Unreachable(m) if m == "TCG+: Io: connection refused"),
        "{error:?}"
    );
}

#[test]
fn test_html_instead_of_json_is_a_layout_error() {
    let error = renewing(Reply::new(200, "<html>")).unwrap_err();
    assert!(is_layout(&error, "not JSON"), "{error:?}");
}

/// A non-JSON 403/5xx page used to be a layout error ("TCG+ changed"), though it is the firewall or maintenance
/// page: the user was told the site's layout changed.
#[test]
fn regression_a_firewall_or_maintenance_page_is_unreachable_not_a_layout_change() {
    for status in [403, 429, 500, 502, 503] {
        let (error, logged) = logs_at(tracing::Level::DEBUG, || {
            renewing(Reply::new(status, "<html>")).unwrap_err()
        });
        assert!(
            matches!(&error, SourceError::Unreachable(m) if m.contains(&format!("HTTP {status}"))),
            "{status}: {error:?}"
        );
        assert!(
            super::logged_at(&logged, "WARN", "firewall"),
            "{status}: {logged}"
        );
    }
}

#[test]
fn test_html_with_another_error_status_is_still_a_layout_error() {
    let error = renewing(Reply::new(418, "<html>")).unwrap_err();
    assert!(is_layout(&error, "HTTP 418"), "{error:?}");
}

/// `"success" not in body` raised `TypeError` for a `null` or number body.
#[test]
fn regression_an_answer_that_is_not_an_object_is_not_a_crash() {
    for body in ["null", "7", "\"text\"", "[1]"] {
        let error = renewing(Reply::new(200, body)).unwrap_err();
        assert!(is_layout(&error, "unexpected answer"), "{body}: {error:?}");
    }
}

/// Same crash on error statuses: `null` or a number as the body of a 400.
#[test]
fn regression_an_error_status_with_a_body_that_is_not_an_object_is_a_refusal() {
    for body in ["null", "7", "\"text\"", "[1]"] {
        let found = renewing(Reply::new(400, body));
        assert!(
            matches!(found, Err(SourceError::Refused(_))),
            "{body}: {found:?}"
        );
    }
}

/// Every call was single-shot: one dropped connection or 503 failed a whole check.
#[test]
fn regression_a_read_that_failed_for_a_moment_is_tried_again() {
    // the first try finds the port closed (connection refused, Python's `ConnectError`); the pause opens it
    let api = FakeApi::refusing();
    let replies = vec![Reply::new(503, ""), ok(json!({"player_name": "Ana"}))];
    api.on_each("GET", "/user/profile", replies);
    let (account, pauses) = account_on(&api);
    assert_eq!(account.account(TOKEN).unwrap().player_name, "Ana");
    // three tries: the refused one never reached the server, the two pauses came between them
    assert_eq!(api.calls("GET", "/user/profile").len(), 2);
    assert_eq!(
        pauses.lock().unwrap_or_else(PoisonError::into_inner).len(),
        2
    );
}

/// A write that failed after reaching TCG+ may have happened: sending it again could enter a player twice.
#[test]
fn regression_a_write_is_never_sent_twice() {
    let api = FakeApi::new();
    api.master();
    let path = format!("/user/event/apply/{EVENT}");
    api.on("POST", &path, too_slow());
    assert!(matches!(
        account(&api).register(TOKEN, EVENT, &[]),
        Err(SourceError::Unreachable(_))
    ));
    assert_eq!(api.calls("POST", &path).len(), 1);
}

#[test]
fn regression_a_withdraw_is_never_sent_twice() {
    let api = FakeApi::new();
    api.entries(json!([]));
    let path = format!("/user/{EVENT}/register");
    api.on("DELETE", &path, Reply::new(503, "<html>"));
    assert!(matches!(
        account(&api).cancel(TOKEN, EVENT),
        Err(SourceError::Unreachable(_))
    ));
    assert_eq!(api.calls("DELETE", &path).len(), 1);
}

#[test]
fn test_success_that_isnt_an_object_is_a_layout_error() {
    let error = renewing(json_reply(200, &json!({"success": []}))).unwrap_err();
    assert!(matches!(error, SourceError::Layout(_)), "{error:?}");
}

#[test]
fn test_tokens_never_reach_the_log() {
    let (found, logged) = logs_at(tracing::Level::TRACE, || renewing(refused(500, json!({}))));
    assert!(matches!(found, Err(SourceError::Refused(_))), "{found:?}");
    assert!(!logged.contains(TOKEN), "{logged}");
}

#[test]
fn unit_a_success_without_its_success_object_is_a_refusal() {
    let found = renewing(json_reply(200, &json!({"other": 1})));
    let Err(SourceError::Refused(refusal)) = found else {
        panic!("not a refusal: {found:?}");
    };
    assert_eq!(refusal.to_string(), "HTTP 200");
}
