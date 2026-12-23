/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.857167
+ Revised: 	2026/12/20 01:11:33.858868
*/

//! Ported from `tests/adapters/test_clavren.py`, "the HTTPS API": only HTTPS or this computer, JSON sent and
//! read, `Retry-After`, and no answer at all. Against a server on 127.0.0.1 instead of a mocked
//! clavren.breren.com: the tests never reach a live service.

use crate::server::{HttpLicenceServer, LICENCE_SERVER};
use bounty_board_http::testing::{Reply, Server, refused_url};
use bounty_board_http::{Client, LICENCE_USER_AGENT, Route};
use bounty_board_licence::LicenceServer;
use serde_json::{Value, json};
use std::time::Duration;

fn client() -> Client {
    Client::new(&Route::Direct).expect("a client")
}

fn server_at(url: &str) -> HttpLicenceServer {
    HttpLicenceServer::new(client(), url).expect("a local server may be plain HTTP")
}

/// An answer with `headers` (raw lines: a header need not be text).
fn answering(status: u16, headers: &[&[u8]], body: &[u8]) -> Reply {
    let reply = Reply::new(status, body);
    headers
        .iter()
        .fold(reply, |reply, line| reply.raw_header(line))
}

#[test]
fn test_a_server_not_over_https_is_refused() {
    for url in [
        "http://clavren.breren.com",
        "ftp://clavren.breren.com",
        "http://192.0.2.10:8080",
        "clavren",
    ] {
        let refused = HttpLicenceServer::new(client(), url)
            .err()
            .expect("refused");
        assert!(refused.to_string().contains("HTTPS"), "{url}: {refused}");
    }
}

#[test]
fn test_this_computer_may_be_plain_http() {
    for url in [
        "http://localhost:8080",
        "http://127.0.0.1:8080/",
        "http://[::1]:8080",
        "http://LOCALHOST:1",
    ] {
        assert!(HttpLicenceServer::new(client(), url).is_ok(), "{url}");
    }
    assert!(HttpLicenceServer::new(client(), LICENCE_SERVER).is_ok());
}

#[test]
fn test_a_post_sends_json_and_reads_the_answer() {
    let local = Server::scripted(vec![Reply::json(
        201,
        r#"{"activation": "a", "token": "t"}"#,
    )]);
    let answer = server_at(&format!("{}/", local.origin()))
        .post("/api/v1/activations", &json!({"key": "K"}));
    let answer = answer.expect("an answer");
    let body = answer.body.map(Value::Object);
    assert_eq!(
        (answer.status, body, answer.retry_after),
        (201, Some(json!({"activation": "a", "token": "t"})), None)
    );
    let sent = &local.requests()[0];
    assert_eq!(sent.line(), "POST /api/v1/activations HTTP/1.1");
    assert_eq!(
        serde_json::from_slice::<Value>(&sent.body).expect("JSON"),
        json!({"key": "K"})
    );
    let head = sent.head.to_ascii_lowercase();
    assert!(
        head.contains(&format!(
            "user-agent: {}",
            LICENCE_USER_AGENT.to_ascii_lowercase()
        )),
        "{head}"
    );
    assert!(head.contains("content-type: application/json"), "{head}");
}

#[test]
fn test_retry_after_is_read_in_seconds() {
    let local = Server::scripted(vec![
        answering(429, &[b"retry-after: 90"], br#"{"error": "rate_limited"}"#),
        answering(429, &[b"retry-after: soon"], b""),
        answering(429, &[b"retry-after: 99999999999999999999999"], b""),
    ]);
    let server = server_at(&local.origin());
    assert_eq!(
        server
            .post("/x", &json!({}))
            .expect("an answer")
            .retry_after,
        Some(90)
    );
    assert_eq!(
        server
            .post("/y", &json!({}))
            .expect("an answer")
            .retry_after,
        None
    );
    assert_eq!(
        server
            .post("/z", &json!({}))
            .expect("an answer")
            .retry_after,
        Some(u64::MAX),
        "Python's int() reads any digits; the licence refuses a wait that long as Python's timedelta does"
    );
}

#[test]
fn regression_a_retry_after_longer_than_python_reads_fails_unexpectedly() {
    // int() refuses more than 4300 digits with ValueError, which the Python app's post doesn't catch.
    let longest = format!("retry-after: {}", "9".repeat(4300));
    let too_long = format!("retry-after: {}", "9".repeat(4301));
    let local = Server::scripted(vec![
        answering(429, &[longest.as_bytes()], b""),
        answering(200, &[too_long.as_bytes()], b"{}"),
    ]);
    let server = server_at(&local.origin());
    let answer = server.post("/x", &json!({})).expect("an answer");
    assert_eq!(answer.retry_after, Some(u64::MAX));
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        server.post("/y", &json!({}))
    }))
    .expect_err("ValueError in Python");
    assert_eq!(
        bounty_board_core::panics::panic_text(panic.as_ref()),
        "Exceeds the limit (4300 digits) for integer string conversion: value has 4301 digits; use \
         sys.set_int_max_str_digits() to increase the limit"
    );
}

#[test]
fn regression_an_answer_is_read_as_json_loads_reads_it() {
    // httpx's response.json() is json.loads(response.content): NaN and Infinity are read, and so are UTF-8 with
    // a BOM, UTF-16 and UTF-32 bodies.
    let utf16: Vec<u8> = r#"{"token": "t"}"#.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let utf32: Vec<u8> =
        r#"{"token": "t"}"#.chars().flat_map(|c| u32::from(c).to_be_bytes()).collect();
    let local = Server::scripted(vec![
        Reply::json(200, r#"{"token": "t", "n": NaN, "i": -Infinity}"#),
        answering(200, &[], "\u{feff}{\"token\": \"t\"}".as_bytes()),
        answering(200, &[], &utf16),
        answering(200, &[], &utf32),
    ]);
    let server = server_at(&local.origin());
    let first = server.post("/x", &json!({})).expect("an answer");
    assert_eq!(
        first.body.map(Value::Object),
        Some(json!({"token": "t", "n": null, "i": null}))
    );
    for _ in 0..3 {
        let answer = server.post("/x", &json!({})).expect("an answer");
        assert_eq!(answer.text("token"), Some("t"));
    }
}

#[test]
fn regression_a_retry_after_of_digits_int_cant_read_is_none_not_a_crash() {
    // "²".isdigit() is true but int("²") raises: a latin-1 header like that used to raise out of the check.
    for header in [&b"retry-after: \xb2"[..], b"retry-after: \xb9\xb2"] {
        let local = Server::scripted(vec![answering(429, &[header], b"")]);
        let answer = server_at(&local.origin())
            .post("/x", &json!({}))
            .expect("an answer");
        assert_eq!(answer.retry_after, None);
    }
}

#[test]
fn test_a_body_that_isnt_a_json_object_is_none() {
    let local = Server::scripted(vec![
        answering(200, &[b"content-type: text/html"], b"<html>proxy</html>"),
        Reply::json(200, "[1]"),
        answering(200, &[], b""),
        answering(200, &[], b"{\"token\": \"\xff\"}"),
    ]);
    let server = server_at(&local.origin());
    for _ in 0..4 {
        assert_eq!(server.post("/x", &json!({})).expect("an answer").body, None);
    }
}

#[test]
fn test_no_answer_is_unreachable() {
    let silent = Server::scripted(vec![Reply::hang(Duration::from_secs(2))]);
    for url in [refused_url(""), silent.origin()] {
        let server = server_at(&url).with_timeout(Duration::from_millis(300));
        let error = server.post("/x", &json!({})).expect_err("no answer");
        assert!(
            error.0.contains("127.0.0.1"),
            "the address is named: {error}"
        );
    }
}
