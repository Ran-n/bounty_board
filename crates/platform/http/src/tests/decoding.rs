/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:17:40.499920
+ Revised: 	2026/12/20 01:11:35.948344
*/

//! Header names in any case, and answers read in the charset they declare (as httpx's `.text`).

use super::client;
use crate::testing::{Reply, Server};
use crate::{Reason, Request};

#[test]
fn unit_header_names_may_be_in_any_case() {
    let server = Server::scripted(vec![Reply::status(200)]);
    let (client, _) = client();
    let read = Request::get(server.url("/v1")).header("X-Accept-Version", "v1");
    assert_eq!(client.send(&read).unwrap().status(), 200);
    let head = server.requests()[0].head.to_ascii_lowercase();
    assert!(head.contains("x-accept-version: v1"), "{head}");
    let bad = Request::get(server.url("/v1")).header("Bad Name", "v1");
    let error = client.send(&bad).unwrap_err();
    assert_eq!(
        error.reason(),
        &Reason::Transport("Http: the request can't be built".into())
    );
}

/// The text of a 200 answer whose `content-type` is `declared` and whose body is `body`.
fn text_of(declared: &str, body: &[u8]) -> String {
    let server = Server::scripted(vec![
        Reply::status(200)
            .header("content-type", declared)
            .body(body),
    ]);
    let (client, _) = client();
    client.send(&Request::get(server.url("/"))).unwrap().text()
}

#[test]
fn unit_text_is_read_in_the_charset_the_answer_declares() {
    assert_eq!(
        text_of("text/html; charset=windows-1252", &[0x80, b'5']),
        "€5"
    );
    assert_eq!(text_of("text/html; Charset=\"ISO-8859-1\"", &[0xe9]), "é");
    assert_eq!(text_of("text/html; charset=utf-8", "é".as_bytes()), "é");
}

#[test]
fn unit_text_without_a_known_charset_is_read_as_utf8() {
    assert_eq!(text_of("text/html", "é".as_bytes()), "é");
    assert_eq!(
        text_of("text/html; charset=no-such-thing", "é".as_bytes()),
        "é"
    );
    assert_eq!(text_of("text/html; boundary", "é".as_bytes()), "é");
}
