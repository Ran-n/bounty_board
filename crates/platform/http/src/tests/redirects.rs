/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:21:27.868865
+ Revised: 	2026/12/20 01:11:39.927312
*/

//! Redirects followed as httpx follows them: the statuses, the method and body after each, the limit, and a 3xx
//! with nowhere to go given back with its status (the Python app's `follow_redirects=True` and
//! `raise_for_status`).

use super::client;
use crate::testing::{Reply, Server};
use crate::{MAX_REDIRECTS, Method, REDIRECT_STATUSES, Reason, Request, redirect::method_after};
use ureq::http::Method as Http;

fn moved(status: u16, to: &str) -> Reply {
    Reply::status(status).header("location", to)
}

/// httpx answered a 302 with no `Location` as the final answer and `raise_for_status` named it `HTTP 302 Found`;
/// the HTTP client failed the request in its own words (`Request: the request failed`), with no status.
#[test]
fn regression_a_redirect_without_a_location_is_the_answer_with_its_status() {
    let server = Server::scripted(vec![Reply::new(302, "nowhere"), Reply::status(302)]);
    let (client, pauses) = client();
    let followed = Request::get(server.url("/a")).follow_redirects();
    let answer = client.send(&followed).unwrap();
    assert_eq!(
        (answer.status(), answer.text()),
        (302, "nowhere".to_owned())
    );
    assert_eq!(client.open(&followed).unwrap().status(), 302);
    assert_eq!((server.total(), pauses.taken()), (2, vec![]));
}

/// `fetch_text` passed anything under 400 as the page: a 304, or a 302 with nowhere to go, was read as its body.
#[test]
fn regression_a_page_fetch_fails_every_final_answer_outside_2xx() {
    for status in [302, 304, 300] {
        let server = Server::scripted(vec![Reply::new(status, "not the page")]);
        let (client, _) = client();
        let error = client.fetch_text(&server.url("/list")).unwrap_err();
        assert_eq!(error.reason(), &Reason::Status(status));
        assert!(error.to_string().ends_with(&crate::status_line(status)));
    }
}

#[test]
fn unit_only_the_statuses_httpx_follows_are_followed() {
    for status in [300, 304, 305, 306] {
        let server = Server::scripted(vec![moved(status, "/b"), Reply::new(200, "b")]);
        let (client, _) = client();
        let read = Request::get(server.url("/a")).follow_redirects();
        assert_eq!(client.send(&read).unwrap().status(), status);
        assert_eq!(server.total(), 1);
    }
    for status in REDIRECT_STATUSES {
        let server = Server::scripted(vec![moved(status, "/b"), Reply::new(200, "b")]);
        let (client, _) = client();
        let read = Request::get(server.url("/a")).follow_redirects();
        let answer = client.send(&read).unwrap();
        assert_eq!(
            (answer.text(), answer.url()),
            ("b".to_owned(), server.url("/b").as_str())
        );
        assert_eq!(server.requests()[1].line(), "GET /b HTTP/1.1", "{status}");
    }
}

#[test]
fn unit_the_method_after_a_redirect_is_httpxs() {
    let (get, head, post, put) = (Http::GET, Http::HEAD, Http::POST, Http::PUT);
    let cases = [
        (&post, 301, &get),
        (&put, 301, &put),
        (&post, 302, &get),
        (&head, 302, &head),
        (&put, 303, &get),
        (&head, 303, &head),
        (&post, 307, &post),
        (&post, 308, &post),
    ];
    for (method, status, after) in cases {
        assert_eq!(&method_after(method, status), after, "{method} {status}");
    }
}

#[test]
fn unit_a_write_redirected_to_a_get_drops_its_body_and_a_307_keeps_it() {
    let server = Server::scripted(vec![
        moved(302, "/b"),
        Reply::status(200),
        moved(307, "/d"),
        Reply::status(200),
    ]);
    let (client, _) = client();
    let post = |path: &str| {
        Request::new(Method::Post, server.url(path))
            .header("authorization", "Bearer t")
            .body("application/json", "{}")
            .follow_redirects()
    };
    assert_eq!(client.send(&post("/a")).unwrap().status(), 200);
    assert_eq!(client.send(&post("/c")).unwrap().status(), 200);
    let seen = server.requests();
    let heads: Vec<String> = seen
        .iter()
        .map(|seen| seen.head.to_ascii_lowercase())
        .collect();
    assert_eq!(seen[1].line(), "GET /b HTTP/1.1");
    assert!(!heads[1].contains("content-length: 2"), "{}", heads[1]);
    assert_eq!(seen[3].line(), "POST /d HTTP/1.1");
    assert!(heads[3].contains("content-length: 2"), "{}", heads[3]);
    assert!(heads[0].contains("authorization") && !heads[1].contains("authorization"));
}

#[test]
fn unit_more_redirects_than_the_limit_fail_the_request() {
    let hops = usize::try_from(MAX_REDIRECTS).unwrap();
    let mut replies: Vec<Reply> = (0..hops).map(|_| moved(302, "/again")).collect();
    replies.push(Reply::new(200, "there"));
    let server = Server::scripted(replies);
    let (client, _) = client();
    let read = Request::get(server.url("/a")).follow_redirects();
    assert_eq!(client.send(&read).unwrap().text(), "there");

    let server = Server::scripted((0..=hops).map(|_| moved(302, "/again")).collect());
    let error = client
        .send(&Request::get(server.url("/a")).follow_redirects())
        .unwrap_err();
    let line = "Redirect: the redirects didn't lead to an answer";
    assert_eq!(
        (error.reason(), server.total()),
        (&Reason::Transport(line.into()), hops + 1)
    );
}

#[test]
fn unit_a_location_that_cannot_be_read_fails_the_request() {
    let server = Server::scripted(vec![moved(302, "http://[::1"), Reply::status(200)]);
    let (client, pauses) = client();
    let error = client
        .send(&Request::get(server.url("/a")).follow_redirects())
        .unwrap_err();
    let line = "Redirect: the redirects didn't lead to an answer";
    assert_eq!(error.reason(), &Reason::Transport(line.into()));
    assert_eq!((server.total(), pauses.taken()), (1, vec![]));
}
