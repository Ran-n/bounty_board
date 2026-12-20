/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.169492
+ Revised: 	2026/12/20 01:11:41.894318
*/

//! Answers whose body the caller reads (downloads), and redirects.

use std::io::Read;

use super::client;
use crate::Request;
use crate::testing::{Reply, Server};

fn read_all(reader: impl Read) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut reader = reader;
    reader.read_to_end(&mut body)?;
    Ok(body)
}

#[test]
fn test_a_stream_leaves_the_body_for_the_caller_to_read() {
    let server = Server::scripted(vec![Reply::status(200).body([b'x'; 1000])]);
    let (client, _) = client();
    let stream = client.open(&Request::get(server.url("/zip"))).unwrap();
    assert_eq!(stream.status(), 200);
    assert_eq!(stream.header("content-length"), Some("1000"));
    assert_eq!(read_all(stream.reader()).unwrap(), vec![b'x'; 1000]);
}

#[test]
fn test_a_stream_is_tried_again_and_the_dropped_try_closed() {
    let server = Server::scripted(vec![Reply::status(503), Reply::new(200, "ok")]);
    let (client, pauses) = client();
    let stream = client.open(&Request::get(server.url("/zip"))).unwrap();
    assert_eq!((stream.status(), pauses.taken().len()), (200, 1));
    assert_eq!(
        read_all(stream.reader()).unwrap(),
        b"ok",
        "the kept try is open"
    );
}

#[test]
fn test_a_stream_follows_redirects_when_asked() {
    let moved = Reply::status(302).header("location", "/files/zip");
    let server = Server::scripted(vec![moved, Reply::new(200, "zip")]);
    let (client, _) = client();
    let read = Request::get(server.url("/latest")).follow_redirects();
    let stream = client.open(&read).unwrap();
    assert_eq!(stream.url(), server.url("/files/zip"));
    assert_eq!(read_all(stream.reader()).unwrap(), b"zip");
}

#[test]
fn unit_a_redirect_is_the_answer_unless_followed() {
    let moved = Reply::status(302).header("location", "/files/zip");
    let server = Server::scripted(vec![moved, Reply::new(200, "zip")]);
    let (client, _) = client();
    let answer = client.send(&Request::get(server.url("/latest"))).unwrap();
    assert_eq!(answer.status(), 302);
    assert_eq!(answer.header("location"), Some("/files/zip"));
    assert_eq!(server.total(), 1);
}

#[test]
fn unit_a_stream_over_the_limit_fails_while_read() {
    let server = Server::scripted(vec![Reply::status(200).body([b'x'; 100])]);
    let (client, _) = client();
    let stream = client
        .open(&Request::get(server.url("/zip")).limit(10))
        .unwrap();
    assert!(read_all(stream.reader()).is_err());
}

#[test]
fn unit_a_stream_honours_retry_after() {
    let first = Reply::status(429).header("retry-after", "2");
    let server = Server::scripted(vec![first, Reply::new(200, "ok")]);
    let (client, pauses) = client();
    let stream = client.open(&Request::get(server.url("/zip"))).unwrap();
    assert_eq!(stream.status(), 200);
    assert_eq!(pauses.taken(), vec![std::time::Duration::from_secs(2)]);
}
