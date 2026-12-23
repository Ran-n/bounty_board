/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.870769
+ Revised: 	2026/12/20 01:11:44.414900
*/

//! `test_telegram_updates.py`: which updates `find_chat_id` reads, and answers that are not JSON objects.

use super::json;
use super::message;
use super::telegram::{TOKEN, telegram};
use bounty_board_alerts::{ChatFinder, Notifier};
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::testing::{Reply, Server};
use serde_json::json as value;

#[test]
fn regression_find_chat_id_asks_for_the_latest_updates_and_takes_the_highest_id() {
    // getUpdates without an offset returns the OLDEST 100 updates, and the code took the last as the newest.
    let server = Server::start(|_| {
        let result = value!([
            {"update_id": 9, "message": {"chat": {"id": 99, "type": "private"}}},
            {"update_id": 3, "message": {"chat": {"id": 33, "type": "private"}}},
        ]);
        json(200, &value!({"ok": true, "result": result}))
    });
    assert_eq!(telegram(&server).find_chat_id().unwrap(), "99");
    assert!(
        server.calls("getUpdates")[0].json()["offset"]
            .as_i64()
            .unwrap()
            < 0
    );
}

#[test]
fn test_find_chat_id_ignores_malformed_updates() {
    let server = Server::start(|_| json(200, &value!({"ok": true, "result": ["x", 3]})));
    assert_eq!(telegram(&server).find_chat_id().unwrap(), "");
    let server = Server::start(|_| json(200, &value!({"ok": true, "result": {"not": "a list"}})));
    assert_eq!(telegram(&server).find_chat_id().unwrap(), "");
}

#[test]
fn regression_a_json_answer_that_is_not_an_object_is_a_notify_error() {
    // data.get raised AttributeError on a JSON list or string.
    let mut settings = bounty_board_settings::Settings::default();
    settings.telegram.enabled = true;
    settings.telegram.chat_id = "42".to_owned();
    let bodies: [&[u8]; 5] = [
        b"[1, 2]",
        b"\"oops\"",
        b"null",
        b"5",
        b"<html>not JSON</html>",
    ];
    for body in bodies {
        let server = Server::start(move |_| Reply::new(200, body));
        let (sent, logged) = logs_at(tracing::Level::TRACE, || {
            telegram(&server).send(&message("t", &["h"], "b", ""), &settings)
        });
        assert!(sent.is_err());
        assert!(!logged.contains(TOKEN), "{logged}");
        let errors: Vec<&str> = logged.lines().filter(|l| l.contains("ERROR")).collect();
        assert_eq!(errors.len(), 1, "{logged}");
        assert!(
            errors[0].contains("bounty_board::notify::telegram"),
            "{logged}"
        );
    }
}
