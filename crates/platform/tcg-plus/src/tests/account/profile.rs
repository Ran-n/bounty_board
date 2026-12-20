/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.777353
+ Revised: 	2026/12/20 01:12:07.590788
*/

//! Who the token belongs to, renewing it, and TCG+'s clock by its answers.

use super::fake::{FakeApi, ok, refused};
use super::{TOKEN, account};
use crate::account::{AUTH_HEADER, account_id};
use base64::Engine;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::{TcgPlusAccount, TcgPlusAccountApi};
use bounty_board_http::testing::Reply;
use jiff::Timestamp;
use serde_json::{Value, json};
use std::sync::Arc;

/// A token shaped like TCG+'s (header.payload.signature, base64url without padding).
pub(super) fn jwt(payload: &Value) -> String {
    let body = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload.to_string());
    format!("eyJhbGciOiJIUzI1NiJ9.{body}.c2lnbmF0dXJl")
}

#[test]
fn test_account_reads_the_account_from_the_token() {
    let api = FakeApi::new();
    let token = jwt(&json!({"bnid": {"userID": 42}}));
    api.on("GET", "/user/profile", ok(json!({"player_name": "Ana"})));
    assert_eq!(
        account(&api).account(&token).unwrap(),
        TcgPlusAccount::new("Ana", "42")
    );
    let last = api.calls("GET", "/user/profile").pop().unwrap();
    assert_eq!(last.header(AUTH_HEADER), Some(token.as_str()));
}

#[test]
fn test_a_token_naming_no_account_gives_no_id() {
    for token in [
        "opaque".to_owned(),
        "a.!!!.c".to_owned(),
        jwt(&json!({"user": 1})),
        jwt(&json!({"bnid": "x"})),
        "a.e30.c".to_owned(),
    ] {
        let (id, logged) = logs_at(tracing::Level::DEBUG, || account_id(&token));
        assert_eq!(id, "", "{token}");
        assert!(logged.contains("names no account"), "{token}");
    }
}

#[test]
fn test_renew_returns_the_fresh_token() {
    let api = FakeApi::new();
    api.on(
        "GET",
        "/user/register/refresh_token",
        ok(json!({"user_token": "jwt-new"})),
    );
    assert_eq!(account(&api).renew(TOKEN).unwrap(), "jwt-new");
    let last = api
        .calls("GET", "/user/register/refresh_token")
        .pop()
        .unwrap();
    assert_eq!(last.header(AUTH_HEADER), Some(TOKEN));
}

#[test]
fn test_401_means_signed_out() {
    let api = FakeApi::new();
    api.on(
        "GET",
        "/user/register/refresh_token",
        refused(401, json!({})),
    );
    assert!(matches!(
        account(&api).renew(TOKEN),
        Err(SourceError::SignedOut(_))
    ));
}

#[test]
fn test_account_finds_the_player_name_wherever_the_profile_keeps_it() {
    let api = FakeApi::new();
    api.on(
        "GET",
        "/user/profile",
        ok(json!({"profile": {"player": {"player_name": "Ran"}}})),
    );
    assert_eq!(
        account(&api).account(TOKEN).unwrap(),
        TcgPlusAccount::named("Ran")
    );
}

#[test]
fn test_account_without_a_name() {
    let api = FakeApi::new();
    api.on(
        "GET",
        "/user/profile",
        ok(json!({"profile": [{"other": 1}]})),
    );
    assert_eq!(
        account(&api).account(TOKEN).unwrap(),
        TcgPlusAccount::named("")
    );
}

#[test]
fn test_every_call_asks_for_the_sites_api_version() {
    let api = FakeApi::new();
    api.on("GET", "/user/profile", ok(json!({"player_name": "Ran"})));
    account(&api).account(TOKEN).unwrap();
    let last = api.calls("GET", "/user/profile").pop().unwrap();
    assert_eq!(last.header("x-accept-version"), Some("v1"));
}

#[test]
fn test_a_renewal_without_a_token_is_a_layout_error() {
    let api = FakeApi::new();
    api.on("GET", "/user/register/refresh_token", ok(json!({})));
    let error = account(&api).renew(TOKEN).unwrap_err();
    assert!(super::is_layout(&error, "no user_token"), "{error:?}");
}

fn dated(date: Option<&str>) -> Reply {
    let reply = Reply::new(200, json!({"success": {"player_name": "Ana"}}).to_string());
    match date {
        Some(date) => reply.header("Date", date),
        None => reply,
    }
}

#[test]
fn test_the_server_clock_comes_from_the_last_answer_date_header() {
    let api = FakeApi::new();
    api.on(
        "GET",
        "/user/profile",
        dated(Some("Sat, 21 Nov 2026 09:00:05 GMT")),
    );
    let account = account(&api);
    assert_eq!(account.server_clock(), None); // no answer yet on this thread
    let before = Timestamp::now();
    account.account("token").unwrap();
    let clock = account.server_clock().unwrap();
    assert_eq!(
        clock.server,
        "2026-11-21T09:00:05Z".parse::<Timestamp>().unwrap()
    );
    assert!(before <= clock.received && clock.received <= Timestamp::now());
}

#[test]
fn test_no_readable_date_gives_no_server_clock() {
    for date in [None, Some("not a date")] {
        let api = FakeApi::new();
        api.on("GET", "/user/profile", dated(date));
        let account = account(&api);
        account.account("token").unwrap();
        assert_eq!(account.server_clock(), None, "{date:?}");
    }
}

#[test]
fn test_each_thread_reads_its_own_answer_clock() {
    let api = FakeApi::new();
    api.on(
        "GET",
        "/user/profile",
        dated(Some("Sat, 21 Nov 2026 09:00:05 GMT")),
    );
    let account = Arc::new(account(&api));
    account.account("token").unwrap();
    let other = Arc::clone(&account);
    let seen = std::thread::spawn(move || other.server_clock())
        .join()
        .unwrap();
    assert_eq!(seen, None);
    assert!(account.server_clock().is_some());
}

#[test]
fn unit_each_account_keeps_its_own_clock_on_a_thread() {
    let api = FakeApi::new();
    api.on(
        "GET",
        "/user/profile",
        dated(Some("Sat, 21 Nov 2026 09:00:05 GMT")),
    );
    let (first, second) = (account(&api), account(&api));
    first.account("token").unwrap();
    assert!(first.server_clock().is_some());
    assert_eq!(second.server_clock(), None);
}
