/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.136689
+ Revised: 	2026/12/20 01:11:41.337940
*/

//! The stop at shutdown: waits end at once, and no read is tried again until the retries resume.

use std::{
    thread,
    time::{Duration, Instant},
};

use super::{HANG, SHORT, client, logs};
use crate::testing::{Reply, Server};
use crate::{Request, Stopper};

#[test]
fn test_a_pause_waits_for_the_seconds_asked() {
    let started = Instant::now();
    assert!(Stopper::default().wait(Duration::from_millis(60)));
    assert!(started.elapsed() >= Duration::from_millis(60));
}

/// The pause was a plain sleep (up to 20 s with Retry-After): lookups kept running past the scheduler's stop.
#[test]
fn regression_a_pause_ends_at_once_when_the_retries_are_stopped() {
    let stopper = Stopper::default();
    let waiting = stopper.clone();
    let started = Instant::now();
    let pause = thread::spawn(move || waiting.wait(Duration::from_secs(30)));
    thread::sleep(Duration::from_millis(50));
    stopper.stop();
    assert!(!pause.join().unwrap(), "a stopped wait says so");
    assert!(started.elapsed() < Duration::from_secs(5));
}

/// Stopping before the wait between tries: the read gives up with the last answer.
#[test]
fn regression_a_read_is_not_tried_again_once_the_retries_are_stopped() {
    let server = Server::scripted(vec![Reply::status(503), Reply::status(200)]);
    let (client, pauses) = client();
    client.stopper().stop();
    assert_eq!(
        client
            .send(&Request::get(server.url("/")))
            .unwrap()
            .status(),
        503
    );
    assert_eq!((server.total(), pauses.taken()), (1, vec![]));
}

#[test]
fn test_a_stop_during_the_wait_gives_up_with_the_last_response() {
    let server = Server::scripted(vec![Reply::status(503), Reply::status(200)]);
    let (client, _) = client();
    let stopper = client.stopper().clone();
    let client = client.with_pause(move |_| stopper.stop());
    assert_eq!(
        client
            .send(&Request::get(server.url("/")))
            .unwrap()
            .status(),
        503
    );
    assert_eq!(server.total(), 1);
}

#[test]
fn regression_stopped_retries_raise_the_last_error() {
    let server = Server::scripted(vec![Reply::hang(HANG), Reply::new(200, "ok")]);
    let (client, _) = client();
    client.stopper().stop();
    let read = Request::get(server.url("/page?token=secret")).timeouts(SHORT);
    let (sent, log) = logs::logged(|| client.send(&read));
    let error = sent.unwrap_err();
    assert_eq!(server.total(), 1);
    assert!(
        log.contains("shutting down") && !log.contains("secret"),
        "{log}"
    );
    assert!(!error.to_string().contains("secret"), "{error}");
}

#[test]
fn test_a_stop_during_the_wait_after_an_error_raises_it() {
    let server = Server::scripted(vec![Reply::hang(HANG), Reply::new(200, "ok")]);
    let (client, _) = client();
    let stopper = client.stopper().clone();
    let client = client.with_pause(move |_| stopper.stop());
    let read = Request::get(server.url("/")).timeouts(SHORT);
    assert!(client.send(&read).is_err());
    assert_eq!(server.total(), 1);
}

#[test]
fn test_retries_work_again_after_resume() {
    let server = Server::scripted(vec![Reply::status(503), Reply::status(200)]);
    let (client, _) = client();
    client.stopper().stop();
    client.stopper().resume();
    assert!(!client.stopper().is_stopped());
    assert_eq!(
        client
            .send(&Request::get(server.url("/")))
            .unwrap()
            .status(),
        200
    );
    assert_eq!(server.total(), 2);
}
