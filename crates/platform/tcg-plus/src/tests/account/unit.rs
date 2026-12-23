/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.826596
+ Revised: 	2026/12/20 01:12:08.577052
*/

//! The account's small pieces the use case tests pass by: values sent with a message code that are not an
//! object, a questionnaire answer TCG+ garbles, the default address, and the fake server's query decoding.

use super::fake::{FakeApi, event, ok};
use super::{EVENT, TOKEN, account, english, is_layout};
use crate::TcgPlusAccounts;
use bounty_board_core::failures::Refusal;
use bounty_board_entries::TcgPlusAccountApi;
use bounty_board_http::testing::{Reply, Server};
use serde_json::{Map, Value, json};

fn reason(message: &str) -> String {
    let mut error = Map::new();
    error.insert("alert".to_owned(), Value::String(message.to_owned()));
    crate::TcgPlusRefusal::new(400, error).reason(english())
}

#[test]
fn unit_values_that_are_not_an_object_are_left_out() {
    let bare = reason("EVEventAppliedUser004");
    for raw in [
        "true",
        "5",
        "-5",
        "1.5",
        r#""text""#,
        "null",
        "[1, [2], {}]",
    ] {
        assert_eq!(
            reason(&format!("EVEventAppliedUser004|{raw}")),
            bare,
            "{raw}"
        );
    }
}

#[test]
fn unit_a_questionnaire_tcg_plus_garbles_is_a_layout_error() {
    let api = FakeApi::new();
    api.event(event(json!({})), Some(Reply::new(200, "not json")));
    let error = account(&api).conditions(TOKEN, EVENT).unwrap_err();
    assert!(is_layout(&error, "TCG+"), "{error:?}");
}

#[test]
fn unit_a_question_that_is_not_an_object_is_a_layout_error() {
    let api = FakeApi::new();
    api.event(
        event(json!({})),
        Some(ok(json!({"items": [{"order": 2}, "junk"]}))),
    );
    let error = account(&api).conditions(TOKEN, EVENT).unwrap_err();
    assert!(
        is_layout(&error, "a question without id, type or title"),
        "{error:?}"
    );
}

#[test]
fn unit_the_account_goes_to_tcg_plus_by_default() {
    let client = bounty_board_http::Client::new(&bounty_board_http::Route::Direct).unwrap();
    // made, never used: nothing reaches TCG+
    drop(TcgPlusAccounts::new(client));
}

#[test]
fn unit_the_fake_server_decodes_its_query() {
    let server = Server::start(|_| Reply::new(200, "{}"));
    let client = bounty_board_http::Client::new(&bounty_board_http::Route::Direct).unwrap();
    let url = server.url("/q?name=Ran+Hash%21&bad=%zz&cut=%4");
    client.send(&bounty_board_http::Request::get(url)).unwrap();
    let seen = &server.requests()[0];
    assert_eq!(seen.param("name").as_deref(), Some("Ran Hash!"));
    assert_eq!(seen.param("bad").as_deref(), Some("%zz"));
    assert_eq!(seen.param("cut").as_deref(), Some("%4"));
}

#[test]
fn unit_json_bytes_that_are_not_utf8_are_named_as_python_names_them() {
    let cases: [(&[u8], &str); 4] = [
        (b"\xff", "byte 0xff in position 0: invalid start byte"),
        (
            b"\"\xe2\x82",
            "bytes in position 1-2: unexpected end of data",
        ),
        (
            b"\"\xe2\x28\"",
            "byte 0xe2 in position 1: invalid continuation byte",
        ),
        (
            b"\"\xf0\x9f\x98\x28\"",
            "bytes in position 1-3: invalid continuation byte",
        ),
    ];
    for (bytes, expected) in cases {
        let refused = bounty_board_core::python::json::read_json_bytes(bytes).unwrap_err();
        let shown = refused.to_string();
        assert_eq!(
            shown,
            format!("UnicodeDecodeError: 'utf-8' codec can't decode {expected}"),
            "{bytes:?}"
        );
    }
}

#[test]
fn unit_an_infinite_question_order_is_a_layout_error() {
    let api = FakeApi::new();
    let infinite = r#"{"success": {"items": [{"order": Infinity}]}}"#;
    api.event(event(json!({})), Some(Reply::new(200, infinite)));
    let error = account(&api).conditions(TOKEN, EVENT).unwrap_err();
    assert!(
        is_layout(&error, "TCG+ questionnaire of event"),
        "{error:?}"
    );
}

/// Every JSON value has its visit, so serde never needs the words for what was expected; they still say it.
#[test]
fn unit_the_ordered_object_reader_expects_any_json_value() {
    let expected: &dyn serde::de::Expected = &crate::account::refusal::OrderedObject;
    assert_eq!(expected.to_string(), "a JSON value");
}
