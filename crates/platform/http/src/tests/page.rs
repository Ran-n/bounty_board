/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.005069
+ Revised: 	2026/12/15 12:07:53.005069
*/

//! The page fetch the official site's and TCG+'s readers share (the Python app's
//! `tests/adapters/official_site/test_client.py`).

use std::{
    net::TcpListener,
    sync::{Arc, Mutex},
};

use super::{
    client, logs, refused_address,
    server::{Reply, Server},
};

const HOME: &str = "current_lat=42.2406&current_lng=-8.7207";

fn hides_home(text: &str) -> bool {
    !text.contains("42.2406") && !text.contains("-8.7207") && !text.contains("current_l")
}

/// The full URL, the user's home included, went to the log file and into the error text, which is stored in
/// the database and shown.
#[test]
fn regression_a_failure_never_shows_the_query_in_the_log_or_the_error() {
    for status in [403, 404, 500] {
        let server = Server::start(vec![Reply::status(status)]);
        let (client, _) = client();
        let list = server.url("/api/list");
        let (fetched, log) = logs::logged(|| client.fetch_text(&format!("{list}?{HOME}")));
        let error = fetched.unwrap_err().to_string();
        assert!(hides_home(&error) && hides_home(&log), "{error}\n{log}");
        assert!(error.contains(&list), "{error}");
        assert_eq!(
            (logs::at(&log, "WARN"), log.lines().count()),
            (1, 1),
            "{log}"
        );
        assert!(log.contains("bounty_board::http"), "{log}");
    }
}

#[test]
fn regression_a_network_failure_never_shows_the_query() {
    let (client, _) = client();
    let url = format!("http://{}/api/list?{HOME}", refused_address());
    let (fetched, log) = logs::logged(|| client.fetch_text(&url));
    let error = fetched.unwrap_err().to_string();
    assert!(hides_home(&error) && hides_home(&log), "{error}\n{log}");
    assert!(error.to_ascii_lowercase().contains("connection"), "{error}");
}

#[test]
fn test_a_success_is_logged_without_the_query() {
    let server = Server::start(vec![Reply::text(200, "abc")]);
    let (client, _) = client();
    let url = format!("{}?{HOME}", server.url("/api/list"));
    let (fetched, log) = logs::logged(|| client.fetch_text(&url));
    assert_eq!(fetched.unwrap(), "abc");
    assert!(hides_home(&log) && log.contains("3 bytes"), "{log}");
}

#[test]
fn test_a_missing_page_is_told_apart() {
    let server = Server::start(vec![Reply::status(404)]);
    let (client, _) = client();
    assert!(
        client
            .fetch_text(&server.url("/gone"))
            .unwrap_err()
            .is_missing()
    );
}

/// One dropped connection or 503 failed the whole check; reads are now tried up to three times.
#[test]
fn regression_a_page_that_fails_for_a_moment_is_tried_again() {
    let address = refused_address();
    let started = Arc::new(Mutex::new(Vec::new()));
    let servers = Arc::clone(&started);
    let (client, pauses) = client();
    let recorded = pauses.clone();
    let client = client.with_pause(move |pause| {
        recorded.0.lock().unwrap().push(pause);
        if servers.lock().unwrap().is_empty() {
            let listener = TcpListener::bind(address).expect("the refused port, now open");
            let replies = vec![Reply::status(503), Reply::text(200, "ok")];
            servers.lock().unwrap().push(Server::on(listener, replies));
        }
    });
    assert_eq!(
        client
            .fetch_text(&format!("http://{address}/list"))
            .unwrap(),
        "ok"
    );
    assert_eq!(
        (pauses.taken().len(), started.lock().unwrap()[0].count()),
        (2, 2)
    );
}

#[test]
fn test_a_page_that_keeps_failing_is_a_fetch_error_after_three_tries() {
    let server = Server::start((0..3).map(|_| Reply::status(503)).collect());
    let (client, _) = client();
    let error = client.fetch_text(&server.url("/list")).unwrap_err();
    assert!(error.to_string().contains("HTTP 503"), "{error}");
    assert_eq!(server.count(), 3);
}

#[test]
fn test_a_page_that_is_forbidden_is_not_tried_again() {
    let server = Server::start(vec![Reply::status(403), Reply::text(200, "ok")]);
    let (client, pauses) = client();
    assert!(client.fetch_text(&server.url("/list")).is_err());
    assert_eq!((server.count(), pauses.taken()), (1, vec![]));
}

/// A scraped link with a control character failed outside the error types the check handles.
#[test]
fn regression_an_address_httpx_cannot_parse_is_a_fetch_error() {
    let (client, _) = client();
    let (fetched, log) = logs::logged(|| client.fetch_text("https://example.test/a\u{0}b"));
    let error = fetched.unwrap_err();
    assert!(error.to_string().contains("unreadable address"), "{error}");
    assert!(log.contains("unreadable address"), "{log}");
}
