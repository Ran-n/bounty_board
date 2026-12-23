/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:21.650240
+ Revised: 	2026/12/20 01:11:50.953492
*/

//! `tests/adapters/test_ticket_pages_resilience.py`: structured data that can't be followed, reads that fail for a
//! moment, and URLs kept out of messages.

use super::offer_lines::ld;
use super::ticket_pages::{records, sites};
use crate::offers::offer_lines;
use crate::ticket_pages::HttpTicketPages;
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::testing::{Reply, Server};
use bounty_board_products::TicketPages;
use proptest::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const URL: &str = "http://shop.test/event";

/// `json.loads` of deeply nested JSON-LD raised `RecursionError`, which isn't a `ValueError`: one hostile or
/// broken block aborted the whole price read.
#[test]
fn regression_deeply_nested_structured_data_is_skipped_not_a_crash() {
    let good = ld(r#"{"@type":"Offer","name":"Entry","price":"5","priceCurrency":"EUR"}"#);
    for depth in [5_000, 100_000] {
        let deep = ld(&format!("{}{}", "[".repeat(depth), "]".repeat(depth)));
        assert_eq!(
            offer_lines(&format!("{deep}{good}")),
            ["Entry Price: 5 EUR"],
            "{depth}"
        );
    }
}

/// Python reads this block (`json.loads` follows it and so does its offer search) and finds its one offer.
#[test]
fn test_structured_data_nested_past_the_walkers_depth_is_skipped_too() {
    let depth = 400;
    let offer = r#"{"@type":"Offer","price":"1","priceCurrency":"EUR"}"#;
    let block = format!("{}{offer}{}", r#"{"a":"#.repeat(depth), "}".repeat(depth));
    assert_eq!(offer_lines(&ld(&block)), [" Price: 1 EUR"]);
}

/// The depths Python 3.12 reads (`offer_lines` called from a script's top level): its offer search follows a
/// list or a scalar down to level 998 and an object to level 997, its reader 2997 nested containers; past either
/// the block is skipped. Past serde_json's 128 levels the Rust port once skipped what Python read.
#[test]
fn unit_structured_data_is_followed_as_deep_as_python_follows_it() {
    let offer = r#"{"@type":"Offer","price":1,"priceCurrency":"EUR"}"#;
    let in_lists = |depth: usize| {
        ld(&format!(
            "{}{offer}{}",
            "[".repeat(depth),
            "]".repeat(depth)
        ))
    };
    let in_objects = |depth: usize| {
        ld(&format!(
            "{}{offer}{}",
            r#"{"a":"#.repeat(depth),
            "}".repeat(depth)
        ))
    };
    for depth in [129, 200, 400, 900, 996] {
        assert_eq!(offer_lines(&in_lists(depth)), [" Price: 1 EUR"], "{depth}");
        assert_eq!(
            offer_lines(&in_objects(depth)),
            [" Price: 1 EUR"],
            "{depth}"
        );
    }
    assert!(offer_lines(&in_lists(997)).is_empty());
    assert!(offer_lines(&in_objects(997)).is_empty());
}

/// Beside an offer, a scalar or an empty list at level 998 is followed; at 999 the block is skipped.
#[test]
fn unit_values_beside_an_offer_are_followed_as_deep_as_python_follows_them() {
    let offer = r#"{"@type":"Offer","price":1,"priceCurrency":"EUR"}"#;
    let beside = |depth: usize, leaf: &str| {
        ld(&format!(
            "[{offer},{}{leaf}{}]",
            "[".repeat(depth),
            "]".repeat(depth)
        ))
    };
    assert_eq!(offer_lines(&beside(996, "1")), [" Price: 1 EUR"]);
    assert!(offer_lines(&beside(997, "1")).is_empty());
    assert_eq!(offer_lines(&beside(997, "")), [" Price: 1 EUR"]);
    assert!(offer_lines(&beside(998, "")).is_empty());
}

/// Inside an offer the search stops, and only the reader's own depth counts (2997 nested containers).
#[test]
fn unit_values_inside_an_offer_are_read_as_deep_as_pythons_reader_reads_them() {
    let inside = |depth: usize| {
        let deep = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        ld(&format!(
            r#"{{"@type":"Offer","price":1,"priceCurrency":"EUR","x":{deep}}}"#
        ))
    };
    assert_eq!(offer_lines(&inside(2996)), [" Price: 1 EUR"]);
    assert!(offer_lines(&inside(2997)).is_empty());
    let deep_price = format!("{}{}", "[".repeat(2996), "]".repeat(2996));
    let priced = ld(&format!(
        r#"{{"@type":"Offer","price":{deep_price},"priceCurrency":"EUR"}}"#
    ));
    let expected = format!(" Price: {deep_price} EUR");
    assert_eq!(offer_lines(&priced), [expected]);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn property_any_structured_data_block_gives_lines_or_nothing(block in r#"[\[\]{}:," 1a]{0,40}"#) {
        prop_assert!(offer_lines(&ld(&block)).iter().all(|line| line.contains(" Price: ")));
    }
}

/// Ticket pages through `server`, whose waits between tries are recorded in the returned list.
fn counting_pauses(server: &Server) -> (HttpTicketPages, Arc<Mutex<Vec<Duration>>>) {
    let pauses = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&pauses);
    let client = server.proxied().with_pause(move |pause| {
        kept.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(pause)
    });
    (HttpTicketPages::new(client), pauses)
}

fn pause_count(pauses: &Mutex<Vec<Duration>>) -> usize {
    pauses.lock().unwrap_or_else(PoisonError::into_inner).len()
}

/// Reads were single-shot: one 503 left an event without a price until the next check.
#[test]
fn regression_a_page_that_fails_for_a_moment_is_tried_again() {
    let calls = AtomicUsize::new(0);
    let server = sites(move |_| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Reply::status(503),
        _ => Reply::page("<p>Price: 5</p>"),
    });
    let (pages, pauses) = counting_pauses(&server);
    assert_eq!(
        pages.read(URL).map(|page| page.text).ok().as_deref(),
        Some("Price: 5")
    );
    assert_eq!((server.count("/event"), pause_count(&pauses)), (2, 1));
}

#[test]
fn test_a_page_that_stays_down_is_a_ticket_page_error_after_three_tries() {
    let server = sites(|_| Reply::status(502));
    let (pages, _) = counting_pauses(&server);
    let error = pages
        .read(URL)
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(error.contains("HTTP 502"), "{error}");
    assert_eq!(server.count("/event"), 3);
}

#[test]
fn test_a_forbidden_page_is_not_tried_again() {
    let server = sites(|_| Reply::status(403));
    let (pages, pauses) = counting_pauses(&server);
    assert!(pages.read(URL).is_err());
    assert_eq!((server.count("/event"), pause_count(&pauses)), (1, 0));
}

#[test]
fn test_the_query_stays_out_of_the_message_and_the_log() {
    let server = sites(|_| Reply::status(404));
    let (pages, _) = counting_pauses(&server);
    let (found, logged) = logs_at(tracing::Level::WARN, || {
        pages.read(&format!("{URL}?token=s3cret"))
    });
    let error = found
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    let messages: String = records(&logged)
        .into_iter()
        .map(|(_, message)| message)
        .collect();
    // every WARNING line of every logger (the HTTP client's included), as Python's `caplog.text`
    assert!(!format!("{error}{logged}").contains("s3cret"), "{logged}");
    assert!(error.contains(URL), "{error}");
    assert!(!messages.is_empty());
}
