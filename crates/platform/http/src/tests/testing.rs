/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:00.909220
+ Revised: 	2026/12/24 09:50:49.907903
*/

//! The local server of the platform crates' tests (`testing`): what it remembers, how it answers, its gate and
//! its stop.

use super::{SHORT, client};
use crate::testing::{Reply, Seen, Server, direct, refused_url};
use crate::{Method, Request};
use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

#[test]
fn unit_a_request_is_remembered_whole() {
    let server = Server::start(|seen| Reply::ok(seen.text()));
    let post = Request::new(Method::Post, server.url("/api/x?name=a+b%26c&flag"))
        .header("x-kind", "test")
        .body("application/json", r#"{"key": 1}"#);
    assert_eq!(direct().send(&post).unwrap().text(), r#"{"key": 1}"#);
    let seen = &server.requests()[0];
    assert_eq!(seen.line(), "POST /api/x?name=a+b%26c&flag HTTP/1.1");
    assert_eq!((seen.host.as_str(), seen.path()), ("127.0.0.1", "/api/x"));
    assert_eq!(seen.param("name").as_deref(), Some("a b&c"));
    assert_eq!(seen.param("flag").as_deref(), Some(""));
    assert_eq!(seen.param("other"), None);
    assert_eq!(
        (seen.header("X-Kind"), seen.header("y")),
        (Some("test"), None)
    );
    assert_eq!(seen.json(), json!({"key": 1}));
    assert_eq!((server.count("/api/x"), server.count("/y")), (1, 0));
    assert_eq!((server.calls("/x").len(), server.calls("/z").len()), (1, 0));
    assert_eq!(Seen::default().param("name"), None);
}

#[test]
fn unit_answers_are_sent_as_the_reply_says() {
    let server = Server::scripted(vec![
        Reply::page("<p>page</p>"),
        Reply::json(201, "{}"),
        Reply::redirect("/next"),
        Reply::ok([b'x'; 2500]).chunked(),
        Reply::ok("abc").trickle(Duration::from_millis(1)),
        Reply::status(200).body("b").raw_header(b"x-raw: \xb2"),
    ]);
    let get = || {
        direct()
            .send(&Request::get(server.url("/")).once())
            .unwrap()
    };
    let page = get();
    assert_eq!(
        page.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    let json = get();
    assert_eq!(
        (json.status(), json.header("content-type")),
        (201, Some("application/json"))
    );
    let moved = get();
    assert_eq!(
        (moved.status(), moved.header("location")),
        (302, Some("/next"))
    );
    assert_eq!(get().bytes(), [b'x'; 2500]);
    assert_eq!(get().text(), "abc");
    assert_eq!(get().text(), "b");
    assert!(
        direct()
            .send(&Request::get(server.url("/")).once())
            .is_err(),
        "the script is over"
    );
    assert_eq!(server.total(), 7);
}

#[test]
fn unit_a_body_cut_short_a_hang_and_a_drop_fail_the_request() {
    for reply in [
        Reply::ok("abc").declaring(10),
        Reply::hang(SHORT.read * 2),
        Reply::dropped(),
    ] {
        let server = Server::start(move |_| reply.clone());
        let read = Request::get(server.url("/")).timeouts(SHORT).once();
        assert!(server.client().send(&read).is_err());
    }
}

#[test]
fn unit_a_closed_server_answers_once_its_gate_opens() {
    let server = Server::closed(|_| Reply::ok("open"));
    let read = Request::get(server.url("/")).once();
    assert!(direct().send(&read).is_err(), "refused");
    let address = server.origin().replace("http://", "");
    assert!(TcpListener::bind(&address).is_err(), "{address} was free");
    server.gate().open();
    server.gate().open(); // again: nothing
    assert_eq!(direct().send(&read).unwrap().text(), "open");
    drop(Server::closed(|_| Reply::ok("never opened")));
}

#[test]
fn unit_any_host_is_served_through_the_server_as_a_proxy() {
    let server = Server::start(|seen| Reply::ok(format!("{}{}", seen.host, seen.target)));
    let asked = Request::get("http://tickets.test/a?b=1");
    assert_eq!(
        server.proxied().send(&asked).unwrap().text(),
        "tickets.test/a?b=1"
    );
    assert_eq!(server.total(), 1, "the tunnel is not a request");
}

#[test]
fn unit_a_connection_that_asks_nothing_is_no_request() {
    let server = Server::start(|_| Reply::ok(""));
    let address = server.origin().replace("http://", "");
    drop(TcpStream::connect(&address).unwrap());
    let mut tunnel = TcpStream::connect(&address).unwrap();
    tunnel
        .write_all(b"CONNECT a.test:80 HTTP/1.1\r\n\r\n")
        .unwrap();
    tunnel.shutdown(std::net::Shutdown::Write).unwrap();
    let mut answer = String::new();
    tunnel.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert_eq!(server.total(), 0);
}

#[test]
fn unit_a_dropped_server_refuses_and_a_refused_address_too() {
    let server = Server::start(|_| Reply::ok(""));
    let url = server.url("/");
    assert!(direct().send(&Request::get(&url).once()).is_ok());
    drop(server);
    let (client, _) = client();
    for url in [url, refused_url("/x")] {
        let error = client.send(&Request::get(url).timeouts(SHORT).once());
        assert!(error.is_err(), "nothing listens");
    }
}

/// The port was let go at once, so another program could take it and answer in the refusal's place.
#[test]
fn regression_a_refused_address_stays_taken_and_refuses_every_time() {
    let url = refused_url("");
    let address = url.trim_start_matches("http://");
    assert!(TcpListener::bind(address).is_err(), "{address} was free");
    for _ in 0..2 {
        let error = direct().send(&Request::get(&url).once()).unwrap_err();
        assert_eq!(error.reason().to_string(), "Io: connection refused");
    }
}
