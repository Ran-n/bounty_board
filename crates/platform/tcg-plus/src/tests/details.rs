/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.934657
+ Revised: 	2026/12/20 01:12:09.863168
*/

//! `tests/adapters/tcg_plus/test_details.py`, its reading cases: one event's page and the master data from a
//! local TCG+, the format names kept, read again only for a new format, and not at once after a failure.

use super::{client, fixture};
use crate::details::{MASTER_RETRY, Monotonic, TcgPlusEventDetails};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::testing::{Reply, Seen, Server};
use bounty_board_stores::StoreEventDetailSource;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const EVENT: &str = "/api/user/event/101";
const MASTER: &str = "/api/masterdata";
const STANDARD: &str = "Constructed : Standard Regulation";

/// A clock the test moves by hand.
#[derive(Clone)]
struct Clock(Arc<Mutex<Instant>>);

impl Clock {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(Instant::now())))
    }

    fn advance(&self, by: Duration) {
        *self.0.lock().expect("the clock") += by;
    }

    fn monotonic(&self) -> Monotonic {
        let now = Arc::clone(&self.0);
        Arc::new(move || *now.lock().expect("the clock"))
    }
}

/// The event page with these format IDs.
fn event_page(ids: &[i64]) -> Value {
    let mut page = fixture("tcg_plus_event.json");
    page["success"]["event"]["game_format_ids"] = json!(ids);
    page
}

/// A local TCG+ whose event 101 names the formats `formats` says now, and whose master data answers
/// `master(nth read)`.
struct Tcg {
    server: Server,
    formats: Arc<Mutex<Vec<i64>>>,
}

fn tcg_plus(master: impl Fn(usize) -> Reply + Send + Sync + 'static) -> Tcg {
    let formats = Arc::new(Mutex::new(vec![226]));
    let (shown, reads) = (Arc::clone(&formats), AtomicUsize::new(0));
    let server = Server::start(move |seen: &Seen| match seen.path() {
        EVENT => Reply::new(200, event_page(&shown.lock().expect("formats")).to_string()),
        MASTER => master(reads.fetch_add(1, Ordering::SeqCst)),
        _ => Reply::new(404, r#"{"error": {"code": 404}}"#),
    });
    Tcg { server, formats }
}

fn good_master(_: usize) -> Reply {
    Reply::new(200, fixture("tcg_plus_masterdata.json").to_string())
}

impl Tcg {
    fn details(&self, clock: &Clock) -> TcgPlusEventDetails {
        TcgPlusEventDetails::at(client(), &self.server.url("/api"), clock.monotonic())
    }

    fn show(&self, ids: &[i64]) {
        *self.formats.lock().expect("formats") = ids.to_vec();
    }
}

#[test]
fn test_fetches_the_event_and_names_its_formats_once() {
    let tcg = tcg_plus(good_master);
    let pages = tcg.details(&Clock::new());
    let first = pages.details(101).expect("a page");
    let second = pages.details(101).expect("a page");
    assert_eq!(first.formats, [STANDARD]);
    assert_eq!(second.formats, first.formats);
    assert_eq!((tcg.server.count(EVENT), tcg.server.count(MASTER)), (2, 1));
}

#[test]
fn test_master_data_is_read_again_for_an_unknown_format() {
    let tcg = tcg_plus(good_master);
    let pages = tcg.details(&Clock::new());
    pages.details(101).expect("a page");
    tcg.show(&[226, 999]);
    let (page, logs) = logs_at(tracing::Level::WARN, || pages.details(101));
    assert_eq!(page.expect("a page").formats, [STANDARD]);
    assert_eq!(tcg.server.count(MASTER), 2);
    assert!(logs.contains("formats [999] have no name"), "{logs}");
}

#[test]
fn regression_a_format_the_master_data_has_no_name_for_is_not_read_again() {
    // a format ID missing from the master data read the master data again on every event opened
    let tcg = tcg_plus(good_master);
    tcg.show(&[226, 999]);
    let pages = tcg.details(&Clock::new());
    for _ in 0..3 {
        assert_eq!(pages.details(101).expect("a page").formats, [STANDARD]);
    }
    assert_eq!(tcg.server.count(MASTER), 1);
}

#[test]
fn regression_formats_without_a_name_stay_known_when_another_turns_up() {
    // a second unnamed format forgot the first, so events with the first read the master data again
    let tcg = tcg_plus(good_master);
    let pages = tcg.details(&Clock::new());
    for ids in [[226, 998], [226, 999], [226, 998], [226, 999]] {
        tcg.show(&ids);
        assert_eq!(pages.details(101).expect("a page").formats, [STANDARD]);
    }
    assert_eq!(tcg.server.count(MASTER), 2);
}

#[test]
fn regression_failed_master_data_is_not_asked_again_at_once() {
    // a failed read left nothing remembered, so every detail page asked /masterdata again
    let tcg = tcg_plus(|_| Reply::new(500, ""));
    let clock = Clock::new();
    let pages = tcg.details(&clock);
    let (_, logs) = logs_at(tracing::Level::WARN, || {
        for _ in 0..3 {
            assert!(pages.details(101).expect("a page").formats.is_empty());
            clock.advance(Duration::from_secs(10));
        }
    });
    assert_eq!(tcg.server.count(MASTER), 1);
    assert_eq!(logs.matches("format names unreadable").count(), 1, "{logs}");
}

#[test]
fn test_master_data_is_read_again_after_the_back_off() {
    let tcg = tcg_plus(|read| {
        if read == 0 {
            Reply::new(500, "")
        } else {
            good_master(read)
        }
    });
    let clock = Clock::new();
    let pages = tcg.details(&clock);
    assert!(pages.details(101).expect("a page").formats.is_empty());
    clock.advance(MASTER_RETRY + Duration::from_secs(1));
    assert_eq!(pages.details(101).expect("a page").formats, [STANDARD]);
    assert_eq!(tcg.server.count(MASTER), 2);
}

#[test]
fn test_unreadable_master_data_leaves_formats_out_with_a_warning() {
    let tcg = tcg_plus(|_| Reply::new(500, ""));
    let (page, logs) = logs_at(tracing::Level::WARN, || {
        tcg.details(&Clock::new()).details(101)
    });
    let page = page.expect("a page");
    assert!(page.formats.is_empty());
    assert_eq!(page.applicants, 7);
    assert!(
        logs.contains("format names unreadable, formats left out for 300 s"),
        "{logs}"
    );
}

#[test]
fn test_missing_event_is_a_fetch_error() {
    let tcg = tcg_plus(good_master);
    let error = tcg
        .details(&Clock::new())
        .details(5)
        .expect_err("no event 5");
    assert!(matches!(error, SourceError::Missing(_)), "{error:?}");
}

#[test]
fn test_unexpected_answer_is_a_layout_error() {
    for text in ["not json", "[]", r#"{"error": {}}"#, r#"{"success": []}"#] {
        let server = Server::start(move |_| Reply::new(200, text));
        let pages =
            TcgPlusEventDetails::at(client(), &server.url("/api"), Clock::new().monotonic());
        let error = pages.details(5).expect_err("unexpected");
        assert!(
            matches!(&error, SourceError::Layout(why) if why.starts_with("TCG+ event 5")),
            "{text}: {error:?}"
        );
    }
}

#[test]
fn unit_the_real_addresses_are_tcg_pluss() {
    let pages = TcgPlusEventDetails::new(client());
    assert!(!pages.reading_master());
    assert_eq!(crate::API_BASE_URL, "https://api.bandai-tcg-plus.com/api");
}
