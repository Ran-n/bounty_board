/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:21:27.839487
+ Revised: 	2026/12/15 19:25:16.104011
*/

//! Requests sent once even as reads ([`Request::once`]): a flaky server is asked one time with the switch, and
//! again without it (the Python app's `fetch_picture`, a plain `client.stream`, against its `http_retry` reads).

use super::{
    HANG, SHORT, client,
    server::{Reply, Server},
};
use crate::{BACKOFF, Request};

/// A server that fails `first`, then answers `ok`.
fn flaky(first: Reply) -> Server {
    Server::start(vec![first, Reply::text(200, "ok")])
}

#[test]
fn test_a_read_sent_once_is_not_tried_again_after_a_transient_status() {
    for status in [429, 502, 503, 504] {
        let server = flaky(Reply::status(status));
        let (client, pauses) = client();
        let read = Request::get(server.url("/p.png")).once();
        assert_eq!(client.send(&read).unwrap().status(), status);
        assert_eq!((server.count(), pauses.taken()), (1, vec![]), "{status}");
    }
}

#[test]
fn test_a_stream_sent_once_is_not_tried_again() {
    let server = flaky(Reply::status(503));
    let (client, pauses) = client();
    let stream = client
        .open(&Request::get(server.url("/p.png")).once())
        .unwrap();
    assert_eq!(stream.status(), 503);
    assert_eq!((server.count(), pauses.taken()), (1, vec![]));
}

#[test]
fn test_a_read_sent_once_fails_at_the_first_timeout() {
    let server = flaky(Reply::Hang(HANG));
    let (client, pauses) = client();
    let read = Request::get(server.url("/p.png")).timeouts(SHORT).once();
    let error = client.open(&read).unwrap_err();
    assert!(error.to_string().contains("Timeout"), "{error}");
    assert_eq!((server.count(), pauses.taken()), (1, vec![]));
}

#[test]
fn test_the_same_flaky_server_is_asked_again_without_the_switch() {
    let server = flaky(Reply::status(503));
    let (client, pauses) = client();
    let stream = client.open(&Request::get(server.url("/p.png"))).unwrap();
    assert_eq!(stream.status(), 200);
    assert_eq!((server.count(), pauses.taken()), (2, vec![BACKOFF]));

    let server = flaky(Reply::Hang(HANG));
    let read = Request::get(server.url("/p.png")).timeouts(SHORT);
    assert_eq!(client.send(&read).unwrap().text(), "ok");
    assert_eq!(server.count(), 2);
}
