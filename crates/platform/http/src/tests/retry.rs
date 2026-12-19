/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.071719
+ Revised: 	2026/12/15 12:07:53.071719
*/

//! Which failures a read is tried again after, how long it waits, and that writes are sent once (the Python
//! app's `tests/adapters/test_http_retry.py`).

use std::{
    net::TcpListener,
    sync::{Arc, Mutex},
    time::Duration,
};

use super::{
    HANG, SHORT, client, logs, refused_address,
    server::{Reply, Server},
};
use crate::{ATTEMPTS, BACKOFF, MAX_WAIT, Method, Request};

#[test]
fn test_a_first_try_that_works_is_not_repeated() {
    let server = Server::start(vec![Reply::text(200, "ok")]);
    let (client, pauses) = client();
    let answer = client.send(&Request::get(server.url("/page"))).unwrap();
    assert_eq!(answer.text(), "ok");
    assert_eq!((server.count(), pauses.taken()), (1, vec![]));
}

#[test]
fn test_transient_statuses_are_tried_again() {
    for status in [429, 502, 503, 504] {
        let server = Server::start(vec![Reply::status(status), Reply::text(200, "ok")]);
        let (client, pauses) = client();
        let answer = client.send(&Request::get(server.url("/page"))).unwrap();
        assert_eq!(answer.text(), "ok", "after {status}");
        assert_eq!((server.count(), pauses.taken()), (2, vec![BACKOFF]));
    }
}

#[test]
fn test_connection_errors_and_timeouts_are_tried_again() {
    let address = refused_address();
    let started = Arc::new(Mutex::new(Vec::new()));
    let servers = Arc::clone(&started);
    let (client, _) = client();
    let client = client.with_pause(move |_| {
        let listener = TcpListener::bind(address).expect("the refused port, now open");
        let server = Server::on(listener, vec![Reply::text(200, "ok")]);
        servers.lock().unwrap().push(server);
    });
    let refused_first = client.send(&Request::get(format!("http://{address}/page")));
    assert_eq!(refused_first.unwrap().text(), "ok");
    assert_eq!(started.lock().unwrap()[0].count(), 1);

    let server = Server::start(vec![Reply::Hang(HANG), Reply::text(200, "ok")]);
    let slow_first = client.send(&Request::get(server.url("/page")).timeouts(SHORT));
    assert_eq!(slow_first.unwrap().text(), "ok");
    assert_eq!(server.count(), 2);
}

#[test]
fn test_other_statuses_are_final_at_once() {
    for status in [400, 401, 403, 404, 500, 501] {
        let server = Server::start(vec![Reply::status(status), Reply::text(200, "ok")]);
        let (client, pauses) = client();
        let answer = client.send(&Request::get(server.url("/page"))).unwrap();
        assert_eq!(answer.status(), status);
        assert_eq!((server.count(), pauses.taken()), (1, vec![]));
    }
}

#[test]
fn test_the_pauses_double() {
    let server = Server::start(vec![
        Reply::status(503),
        Reply::status(503),
        Reply::status(503),
    ]);
    let (client, pauses) = client();
    let answer = client.send(&Request::get(server.url("/page"))).unwrap();
    assert_eq!(answer.status(), 503);
    assert_eq!(pauses.taken(), vec![BACKOFF, 2 * BACKOFF]);
}

#[test]
fn test_after_the_last_try_the_last_response_is_returned() {
    let server = Server::start((0..ATTEMPTS).map(|_| Reply::status(502)).collect());
    let (client, _) = client();
    let answer = client.send(&Request::get(server.url("/page"))).unwrap();
    assert_eq!(answer.status(), 502);
    assert_eq!(server.count(), ATTEMPTS as usize);
}

#[test]
fn test_after_the_last_try_the_last_error_is_raised() {
    let server = Server::start((0..ATTEMPTS).map(|_| Reply::Hang(HANG)).collect());
    let (client, _) = client();
    let error = client
        .send(&Request::get(server.url("/page")).timeouts(SHORT))
        .unwrap_err();
    assert!(error.to_string().contains("Timeout"), "{error}");
    assert_eq!((error.status(), server.count()), (None, ATTEMPTS as usize));
}

#[test]
fn test_other_errors_are_not_tried_again() {
    let server = Server::start(vec![Reply::Drop, Reply::text(200, "ok")]);
    let (client, pauses) = client();
    assert!(client.send(&Request::get(server.url("/page"))).is_err());
    assert_eq!((server.count(), pauses.taken()), (1, vec![]));
}

/// Reads were single-shot; the retries must not turn writes into retried ones: a write that failed after
/// reaching the server may have happened.
#[test]
fn regression_a_write_is_sent_once() {
    for method in [Method::Post, Method::Delete, Method::Put, Method::Patch] {
        let server = Server::start(vec![Reply::status(503), Reply::text(200, "ok")]);
        let (client, pauses) = client();
        let write = Request::new(method, server.url("/page")).body("application/json", "{}");
        assert_eq!(client.send(&write).unwrap().status(), 503, "{method:?}");
        assert_eq!((server.count(), pauses.taken()), (1, vec![]));
    }
}

#[test]
fn test_a_write_that_times_out_raises_at_once() {
    let server = Server::start(vec![Reply::Hang(HANG), Reply::text(200, "ok")]);
    let (client, _) = client();
    let write = Request::new(Method::Post, server.url("/page")).timeouts(SHORT);
    assert!(client.send(&write).is_err());
    assert_eq!(server.count(), 1);
}

#[test]
fn unit_a_head_is_a_read_and_tried_again() {
    let server = Server::start(vec![Reply::status(503), Reply::status(200)]);
    let (client, _) = client();
    let head = Request::new(Method::Head, server.url("/page"));
    assert_eq!(client.send(&head).unwrap().status(), 200);
    assert_eq!(server.count(), 2);
}

/// The pause a 429 asking `asked` leads to (or a 503, with `status`).
fn pause_after(status: u16, asked: &str) -> Vec<Duration> {
    let first = Reply::status(status).header("retry-after", asked);
    let server = Server::start(vec![first, Reply::status(200)]);
    let (client, pauses) = client();
    client.send(&Request::get(server.url("/page"))).unwrap();
    pauses.taken()
}

#[test]
fn test_retry_after_is_honoured() {
    assert_eq!(pause_after(429, "4"), vec![Duration::from_secs(4)]);
    assert_eq!(pause_after(429, " 0.5 "), vec![Duration::from_millis(500)]);
}

#[test]
fn test_retry_after_is_capped() {
    assert_eq!(pause_after(429, "3600"), vec![MAX_WAIT]);
    assert_eq!(pause_after(429, "inf"), vec![MAX_WAIT]);
}

#[test]
fn test_an_unusable_retry_after_falls_back_to_the_backoff() {
    for value in ["Wed, 21 Oct 2026 07:28:00 GMT", "soon", "nan", "-5", ""] {
        assert_eq!(pause_after(429, value), vec![BACKOFF], "{value:?}");
    }
}

#[test]
fn test_retry_after_only_counts_for_429() {
    assert_eq!(pause_after(503, "7"), vec![BACKOFF]);
}

#[test]
fn test_a_retry_is_logged_without_the_query() {
    let server = Server::start(vec![Reply::status(503), Reply::status(200)]);
    let (client, _) = client();
    let page = server.url("/page");
    let read = Request::get(format!("{page}?current_lat=42.2&current_lng=-8.7"));
    let (answer, log) = logs::logged(|| client.send(&read));
    assert_eq!(answer.unwrap().status(), 200);
    assert_eq!(
        (logs::at(&log, "INFO"), log.lines().count()),
        (1, 1),
        "{log}"
    );
    assert!(
        log.contains(&page) && !log.contains("42.2") && !log.contains("-8.7"),
        "{log}"
    );
}

#[test]
fn unit_the_default_pause_waits_for_real() {
    let first = Reply::status(429).header("retry-after", "0.05");
    let server = Server::start(vec![first, Reply::status(200)]);
    let client = crate::Client::new(&crate::Route::Direct).unwrap();
    let started = std::time::Instant::now();
    assert_eq!(
        client
            .send(&Request::get(server.url("/")))
            .unwrap()
            .status(),
        200
    );
    assert!(started.elapsed() >= Duration::from_millis(50));
}
