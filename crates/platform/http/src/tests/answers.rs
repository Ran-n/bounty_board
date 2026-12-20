/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.852185
+ Revised: 	2026/12/20 01:11:35.701522
*/

//! What an answer read whole gives, its size limit, and requests that can't be sent.

use super::client;
use crate::testing::{Reply, Server};
use crate::{Method, Reason, Request};

#[test]
fn unit_an_answer_gives_its_status_headers_address_and_body() {
    let answer = Reply::new(201, "caf\u{e9}").header("x-kind", "page");
    let server = Server::scripted(vec![answer]);
    let (client, _) = client();
    let page = client.send(&Request::get(server.url("/page"))).unwrap();
    assert_eq!((page.status(), page.header("x-kind")), (201, Some("page")));
    assert_eq!(
        (page.url(), page.text()),
        (server.url("/page").as_str(), "café".to_owned())
    );
    assert_eq!(page.header("x-missing"), None);
    assert_eq!(page.into_bytes(), "café".as_bytes());
}

#[test]
fn unit_bytes_that_are_not_utf8_read_as_replacement_characters() {
    let server = Server::scripted(vec![Reply::status(200).body([b'a', 0xff])]);
    let (client, _) = client();
    let page = client.send(&Request::get(server.url("/"))).unwrap();
    assert_eq!(
        (page.bytes(), page.text()),
        (&[b'a', 0xff][..], "a\u{fffd}".to_owned())
    );
}

#[test]
fn unit_an_answer_over_the_limit_is_refused() {
    let server = Server::scripted(vec![Reply::status(200).body([b'x'; 100])]);
    let (client, _) = client();
    let error = client
        .send(&Request::get(server.url("/big")).limit(10))
        .unwrap_err();
    assert!(error.to_string().contains("BodyExceedsLimit"), "{error}");
}

#[test]
fn unit_an_error_status_becomes_an_error_only_when_asked() {
    let server = Server::scripted(vec![Reply::status(500), Reply::status(302)]);
    let (client, _) = client();
    let failed = client.send(&Request::get(server.url("/a?k=v"))).unwrap();
    let error = failed.error_for_status().unwrap_err();
    assert_eq!(
        (error.status(), error.url()),
        (Some(500), format!("{}?…", server.url("/a")).as_str())
    );
    assert!(!error.is_missing());
    let moved = client.send(&Request::get(server.url("/b"))).unwrap();
    assert_eq!(moved.error_for_status().unwrap().status(), 302);
}

#[test]
fn unit_a_request_that_cannot_be_built_is_refused_before_sending() {
    let (client, pauses) = client();
    let bad_header = Request::new(Method::Post, "http://127.0.0.1:9/").header("x-token", "a\nb");
    let error = client.send(&bad_header).unwrap_err();
    assert_eq!(
        error.reason(),
        &Reason::Transport("Http: the request can't be built".into())
    );
    let error = client
        .open(&Request::get("http://exa mple.test/"))
        .unwrap_err();
    assert_eq!(
        error.reason(),
        &Reason::Transport("BadUri: the address can't be read".into())
    );
    assert!(pauses.taken().is_empty());
}

#[test]
fn unit_a_body_is_sent_with_its_type() {
    let server = Server::scripted(vec![Reply::status(204)]);
    let (client, _) = client();
    let post = Request::new(Method::Post, server.url("/api")).body("application/json", "{\"a\":1}");
    assert_eq!(post.url(), server.url("/api"));
    assert_eq!(client.send(&post).unwrap().status(), 204);
    let seen = &server.requests()[0];
    assert_eq!(seen.line(), "POST /api HTTP/1.1");
    assert!(
        seen.head
            .to_ascii_lowercase()
            .contains("content-type: application/json")
    );
}
