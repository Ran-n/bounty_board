/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.714329
+ Revised: 	2026/12/20 01:59:01.979283
*/

//! `test_notifiers.py`'s Telegram cases: messages, refusals, the token, rate limits and finding the chat, against
//! a local stand-in for the Bot API.

use super::json;
use super::{locked_vault, message, msg, telegram_settings, vault_with};
use crate::telegram::TelegramNotifier;
use bounty_board_alerts::{Batching, ChatFinder, Notifier, NotifyError, PersonalNotifier};
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::testing::{Reply, Seen, Server, direct, refused_url};
use bounty_board_settings::ports::TELEGRAM_TOKEN;
use bounty_board_settings::testing::FakeVault;
use serde_json::json as value;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub(super) const TOKEN: &str = "123:abc";

pub(super) fn ok() -> Reply {
    json(200, &value!({"ok": true, "result": {}}))
}

/// The notifier on `server`, with the token saved.
pub(super) fn telegram(server: &Server) -> TelegramNotifier {
    TelegramNotifier::new(vault_with(TELEGRAM_TOKEN, TOKEN), direct()).with_api(&server.origin())
}

/// The path of a Bot API method.
pub(super) fn path(method: &str) -> String {
    format!("/bot{TOKEN}/{method}")
}

fn updates(list: serde_json::Value) -> Server {
    Server::start(move |_| json(200, &value!({"ok": true, "result": list.clone()})))
}

#[test]
fn test_telegram_send() {
    let server = Server::start(|_| ok());
    telegram(&server)
        .send(&msg(), &telegram_settings())
        .unwrap();
    let [call]: [Seen; 1] = server.calls("sendMessage").try_into().unwrap();
    assert_eq!(call.target, path("sendMessage"));
    assert_eq!(call.json()["chat_id"], "42");
    assert!(call.text().contains("full body"));
}

#[test]
fn test_telegram_to_a_player_goes_to_their_chat() {
    let server = Server::start(|_| ok());
    telegram(&server)
        .send_to("77", &msg(), &telegram_settings())
        .unwrap();
    assert_eq!(server.calls("sendMessage")[0].json()["chat_id"], "77");
}

#[test]
fn test_telegram_rejection_and_network_errors() {
    let server =
        Server::start(|_| json(400, &value!({"ok": false, "description": "chat not found"})));
    let NotifyError(shown) = telegram(&server)
        .send(&msg(), &telegram_settings())
        .unwrap_err();
    assert!(shown.contains("Telegram can't find that chat"), "{shown}");
    let offline = TelegramNotifier::new(vault_with(TELEGRAM_TOKEN, TOKEN), direct())
        .with_api(&refused_url(""));
    let (sent, logged) = logs_at(tracing::Level::TRACE, || {
        offline.send(&msg(), &telegram_settings())
    });
    let NotifyError(shown) = sent.unwrap_err();
    assert!(
        shown.contains("Couldn't reach Telegram") && !shown.contains(TOKEN),
        "{shown}"
    );
    assert!(!logged.contains(TOKEN), "{logged}");
    // the kind of fault is logged, as Python logged the exception's type
    assert!(
        logged.contains("telegram sendMessage failed: Io: ")
            || logged.contains("telegram sendMessage failed: ConnectionFailed"),
        "{logged}"
    );
}

#[test]
fn test_telegram_refusals_say_what_went_wrong() {
    let cases = [
        (401, "Unauthorized", "Telegram doesn't accept the bot token"),
        (404, "Not Found", "Telegram doesn't accept the bot token"),
        (
            403,
            "Forbidden: bot was blocked by the user",
            "The bot can't write to that chat",
        ),
        (
            400,
            "Bad Request: message is too long",
            "Telegram refused the message.",
        ),
        (429, "Too Many Requests", "Telegram is limiting messages"),
    ];
    for (status, description, text) in cases {
        let body = value!({"ok": false, "error_code": status, "description": description});
        let server = Server::start(move |_| json(status, &body));
        let (sent, logged) = logs_at(tracing::Level::TRACE, || {
            telegram(&server).send(&msg(), &telegram_settings())
        });
        let NotifyError(shown) = sent.unwrap_err();
        assert!(
            shown.contains(text) && !shown.contains(description),
            "{shown}"
        );
        assert!(
            logged.contains(description) && !logged.contains(TOKEN),
            "{logged}"
        );
    }
}

#[test]
fn unit_a_refusal_without_an_error_code_goes_by_the_http_status() {
    let server = Server::start(|_| json(401, &value!({"ok": false, "description": 7})));
    let NotifyError(shown) = telegram(&server)
        .send(&msg(), &telegram_settings())
        .unwrap_err();
    assert!(shown.contains("doesn't accept the bot token"), "{shown}");
    let server = Server::start(|_| json(400, &value!({"ok": 0})));
    let NotifyError(shown) = telegram(&server)
        .send(&msg(), &telegram_settings())
        .unwrap_err();
    assert!(shown.contains("Telegram refused the message."), "{shown}");
}

/// JSON's own forms (`true`, `null`) were logged, and an answer with one of the numbers only Python reads was none.
#[test]
fn regression_odd_values_in_a_refusal_are_read_and_logged_as_python_does() {
    for (description, written) in [("true", "True"), ("null", "None"), ("NaN", "nan")] {
        let body = format!(r#"{{"ok": false, "error_code": 400, "description": {description}}}"#);
        let server = Server::start(move |_| Reply::status(400).body(body.as_str()));
        let (_, logged) = logs_at(tracing::Level::ERROR, || {
            telegram(&server)
                .send(&msg(), &telegram_settings())
                .unwrap_err()
        });
        let line = format!("telegram sendMessage refused: 400 {written}");
        assert!(logged.contains(&line), "{logged}");
    }
}

#[test]
fn test_telegram_without_token() {
    let notifier = TelegramNotifier::new(Arc::new(FakeVault::default()), direct());
    let NotifyError(shown) = notifier.send(&msg(), &telegram_settings()).unwrap_err();
    assert!(shown.contains("no Telegram bot token"), "{shown}");
}

#[test]
fn test_telegram_vault_failure_is_notify_error() {
    let notifier = TelegramNotifier::new(locked_vault(), direct());
    let (sent, logged) = logs_at(tracing::Level::ERROR, || {
        notifier.send(&msg(), &telegram_settings())
    });
    let NotifyError(shown) = sent.unwrap_err();
    assert!(
        shown.contains("couldn't be read from Windows Credential Manager"),
        "{shown}"
    );
    assert!(
        logged.contains("locked") && logged.contains("bounty_board::notify::telegram"),
        "{logged}"
    );
}

#[test]
fn test_find_chat_id_uses_latest_message() {
    let server = updates(value!([
        {"update_id": 1, "message": {"chat": {"id": 11, "type": "private"}}},
        {"update_id": 2, "edited_message": {}},
        {"update_id": 3, "message": {"chat": {"id": 33, "type": "private"}}},
    ]));
    assert_eq!(telegram(&server).find_chat_id().unwrap(), "33");
}

#[test]
fn regression_find_chat_id_prefers_a_private_chat_to_newer_groups() {
    // The newest chat of any kind was taken, so a group's ID could be saved over the user's own chat.
    let server = updates(value!([
        {"update_id": 1, "message": {"chat": {"id": 11, "type": "private"}}},
        {"update_id": 2, "message": {"chat": {"id": -100, "type": "supergroup"}}},
        {"update_id": 3, "message": {"chat": {"id": -200, "type": "group"}}},
    ]));
    assert_eq!(telegram(&server).find_chat_id().unwrap(), "11");
}

#[test]
fn test_find_chat_id_takes_the_newest_group_when_no_private_chat_wrote() {
    // Players sharing one chat (a family's group) get their alerts there: a group alone is still found.
    let server = updates(value!([
        {"update_id": 1, "message": {"chat": {"id": -100, "type": "supergroup"}}},
        {"update_id": 2, "message": {"chat": {"id": -200, "type": "group"}}},
    ]));
    assert_eq!(telegram(&server).find_chat_id().unwrap(), "-200");
}

#[test]
fn test_find_chat_id_none() {
    let server = updates(value!([]));
    let (found, logged) = logs_at(tracing::Level::WARN, || telegram(&server).find_chat_id());
    assert_eq!(found.unwrap(), "");
    assert!(logged.contains("no messages to the bot found"), "{logged}");
}

#[test]
fn unit_a_chat_id_sent_as_text_or_without_a_type_is_kept_as_it_is() {
    let server = updates(value!([{"update_id": 1, "message": {"chat": {"id": "@family"}}}]));
    let (found, logged) = logs_at(tracing::Level::INFO, || telegram(&server).find_chat_id());
    assert_eq!(found.unwrap(), "@family");
    assert!(logged.contains("found a telegram unknown chat"), "{logged}");
}

#[test]
fn test_long_telegram_text_is_truncated() {
    let server = Server::start(|_| ok());
    telegram(&server)
        .send(
            &message("t", &[], &"x".repeat(5000), ""),
            &telegram_settings(),
        )
        .unwrap();
    let text = server.calls("sendMessage")[0].json()["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(text.chars().count(), 4096);
    assert!(text.ends_with('…'));
}

#[test]
fn test_only_telegram_sends_alerts_one_by_one() {
    let server = Server::start(|_| ok());
    let email = crate::email::EmailNotifier::smtp(Arc::new(FakeVault::default()));
    let toast = crate::toast::ToastNotifier::windows();
    let batching = [
        telegram(&server).batching(),
        email.batching(),
        toast.batching(),
    ];
    assert_eq!(
        batching,
        [Batching::PerAlert, Batching::Together, Batching::Together]
    );
    assert_eq!(telegram(&server).channel(), "telegram");
    assert!(telegram(&server).is_enabled(&telegram_settings()));
}

#[test]
fn test_telegram_without_a_picture_sends_text_without_preview() {
    let server = Server::start(|_| ok());
    telegram(&server)
        .send(&msg(), &telegram_settings())
        .unwrap();
    assert_eq!(
        server.calls("sendMessage")[0].json()["link_preview_options"],
        value!({"is_disabled": true})
    );
}

/// A 429 that asks to wait `seconds`.
fn limited(seconds: i64) -> Reply {
    let body = value!({"ok": false, "error_code": 429, "description": "Too Many Requests", "parameters": {"retry_after": seconds}});
    json(429, &body)
}

/// The notifier on `server`, its waits recorded in `sleeps`.
fn recording(server: &Server, sleeps: &Arc<Mutex<Vec<Duration>>>) -> TelegramNotifier {
    let sleeps = Arc::clone(sleeps);
    telegram(server).with_sleep(move |wait| sleeps.lock().unwrap().push(wait))
}

#[test]
fn test_telegram_waits_out_its_rate_limit_and_sends() {
    let calls = Arc::new(Mutex::new(0));
    let counted = Arc::clone(&calls);
    let server = Server::start(move |_| {
        let mut n = counted.lock().unwrap();
        *n += 1;
        if *n == 1 { limited(3) } else { ok() }
    });
    let sleeps = Arc::default();
    let (sent, logged) = logs_at(tracing::Level::WARN, || {
        recording(&server, &sleeps).send(&msg(), &telegram_settings())
    });
    sent.unwrap();
    assert_eq!(*sleeps.lock().unwrap(), [Duration::from_secs(3)]);
    assert_eq!(server.calls("sendMessage").len(), 2);
    assert!(logged.contains("rate limit"), "{logged}");
}

#[test]
fn test_telegram_gives_up_on_a_rate_limit_that_lasts() {
    let server = Server::start(|_| limited(1));
    let sleeps = Arc::default();
    let NotifyError(shown) = recording(&server, &sleeps)
        .send(&msg(), &telegram_settings())
        .unwrap_err();
    assert!(shown.contains("Telegram is limiting messages"), "{shown}");
    assert_eq!(*sleeps.lock().unwrap(), [Duration::from_secs(1); 2]);
    assert_eq!(server.calls("sendMessage").len(), 3);
}

#[test]
fn test_telegram_wont_wait_minutes_for_its_rate_limit() {
    let server = Server::start(|_| limited(600));
    let sleeps = Arc::default();
    assert!(
        recording(&server, &sleeps)
            .send(&msg(), &telegram_settings())
            .is_err()
    );
    assert!(sleeps.lock().unwrap().is_empty());
    assert_eq!(server.calls("sendMessage").len(), 1);
}

#[test]
fn unit_the_api_address_may_end_with_a_slash() {
    let server = Server::start(|_| ok());
    let notifier = TelegramNotifier::new(vault_with(TELEGRAM_TOKEN, TOKEN), direct())
        .with_api(&format!("{}/", server.origin()));
    notifier.send(&msg(), &telegram_settings()).unwrap();
    assert_eq!(server.requests()[0].target, path("sendMessage"));
}

#[test]
fn unit_ok_is_read_as_python_reads_it() {
    let cases = [
        (value!(true), true),
        (value!(1), true),
        (value!(0.0), false),
        (value!("yes"), true),
        (value!(""), false),
        (value!([1]), true),
        (value!([]), false),
        (value!({"a": 1}), true),
        (value!({}), false),
        (value!(null), false),
    ];
    for (ok, sent) in cases {
        let body = value!({"ok": ok.clone(), "result": {}, "description": "nope"});
        let server = Server::start(move |_| json(200, &body));
        assert_eq!(
            telegram(&server).send(&msg(), &telegram_settings()).is_ok(),
            sent,
            "{ok}"
        );
    }
}
