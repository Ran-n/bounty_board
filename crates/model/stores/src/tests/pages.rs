/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.746322
+ Revised: 	2026/12/20 16:32:06.058165
*/

//! `tests/application/test_store_event_details.py`: reading a store event's TCG+ page, kept a few minutes, read
//! again on request, and what was read before survives a failed read; concurrent opens share one read.

use crate::details::StoreEventDetails;
use crate::pages::{FRESH_FOR, StoreEventPages};
use crate::ports::StoreEventDetailSource;
use crate::testing::{FakeStoreEventDetails, store_event_details};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::testing::{FakeClock, start};
use jiff::SignedDuration;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::thread;
use std::time::{Duration, Instant};

fn page(applicants: i64) -> Result<StoreEventDetails, SourceError> {
    Ok(StoreEventDetails {
        applicants,
        ..store_event_details(101)
    })
}

fn world() -> (Arc<FakeStoreEventDetails>, FakeClock, StoreEventPages) {
    let source = Arc::new(FakeStoreEventDetails::default());
    source.set(101, page(5));
    let clock = FakeClock::new(start());
    let pages = StoreEventPages::new(source.clone(), Arc::new(clock.clone()));
    (source, clock, pages)
}

fn after(span: SignedDuration) -> jiff::Timestamp {
    start().checked_add(span).expect("a later moment")
}

#[test]
fn test_read_stamps_when_and_remembers() {
    let (source, _, pages) = world();
    assert!(pages.last_read(101).is_none());
    let d = pages.read(101).expect("a page");
    assert_eq!(d.applicants, 5);
    assert_eq!(d.read_at, Some(start()));
    assert_eq!(pages.last_read(101), Some(d));
    assert_eq!(source.read_ids(), [101]);
}

#[test]
fn test_read_again_within_fresh_for_costs_no_request() {
    let (source, clock, pages) = world();
    pages.read(101).expect("a page");
    clock.set(after(FRESH_FOR - SignedDuration::from_secs(1)));
    assert_eq!(pages.read(101).expect("a page").read_at, Some(start()));
    assert_eq!(source.read_ids(), [101]);
}

#[test]
fn test_read_after_fresh_for_asks_tcg_plus_again() {
    let (source, clock, pages) = world();
    pages.read(101).expect("a page");
    source.set(101, page(9));
    clock.set(after(FRESH_FOR));
    let d = pages.read(101).expect("a page");
    assert_eq!(d.applicants, 9);
    assert_eq!(d.read_at, Some(after(FRESH_FOR)));
    assert_eq!(source.read_ids(), [101, 101]);
}

#[test]
fn test_fresh_read_skips_what_was_kept() {
    let (source, _, pages) = world();
    pages.read(101).expect("a page");
    pages.read_fresh(101).expect("a page");
    assert_eq!(source.read_ids(), [101, 101]);
}

#[test]
fn test_failed_read_raises_and_keeps_what_was_read() {
    let (source, _, pages) = world();
    let first = pages.read(101).expect("a page");
    source.set(101, Err(SourceError::Unreachable("TCG+ down".to_owned())));
    let error = pages.read_fresh(101).expect_err("TCG+ is down");
    assert!(error.to_string().contains("TCG+ down"));
    assert_eq!(pages.last_read(101), Some(first));
}

#[test]
fn test_unknown_event_raises_and_keeps_nothing() {
    let (_, _, pages) = world();
    assert!(pages.read(7).is_err());
    assert!(pages.last_read(7).is_none());
}

#[test]
fn test_reads_are_logged() {
    let (_, _, pages) = world();
    let (_, logs) = logs_at(tracing::Level::INFO, || pages.read(101));
    assert!(
        logs.contains("bounty_board::stores: read TCG+ event 101: 5 entered"),
        "{logs}"
    );
}

/// A source whose first read waits at a barrier, so several callers arrive while it is under way; the reads after
/// it go straight through.
struct Slow {
    inner: FakeStoreEventDetails,
    started: Barrier,
    release: Barrier,
    gated: AtomicBool,
}

impl Slow {
    fn new(outcome: Result<StoreEventDetails, SourceError>) -> Arc<Self> {
        let inner = FakeStoreEventDetails::default();
        inner.set(101, outcome);
        Arc::new(Self {
            inner,
            started: Barrier::new(2),
            release: Barrier::new(2),
            gated: AtomicBool::new(true),
        })
    }
}

impl StoreEventDetailSource for Slow {
    fn details(&self, event_id: i64) -> Result<StoreEventDetails, SourceError> {
        if self.gated.swap(false, Ordering::SeqCst) {
            self.started.wait();
            self.release.wait();
        }
        self.inner.details(event_id)
    }
}

type Results = Arc<Mutex<Vec<Result<StoreEventDetails, SourceError>>>>;

/// Waits until `count` callers have reached the read of event 101 under way.
fn until_callers(pages: &StoreEventPages, count: usize) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while pages.callers_of(101) < count {
        assert!(Instant::now() < deadline, "{count} callers never came");
        thread::sleep(Duration::from_millis(1));
    }
}

/// `count` threads reading event 101 once the first of them is under way; their results once all have ended.
fn concurrent(source: &Arc<Slow>, count: usize) -> (Arc<StoreEventPages>, Results) {
    let pages = Arc::new(StoreEventPages::new(
        source.clone(),
        Arc::new(FakeClock::new(start())),
    ));
    let results: Results = Arc::default();
    let reader = |pages: &Arc<StoreEventPages>| {
        let (pages, results) = (Arc::clone(pages), Arc::clone(&results));
        thread::spawn(move || {
            let outcome = pages.read(101);
            results.lock().expect("results").push(outcome);
        })
    };
    let mut threads = vec![reader(&pages)];
    source.started.wait();
    threads.extend((1..count).map(|_| reader(&pages)));
    until_callers(&pages, count);
    source.release.wait();
    for thread in threads {
        thread.join().expect("a reader");
    }
    (pages, results)
}

#[test]
fn regression_two_opens_of_one_event_read_tcg_plus_once() {
    let source = Slow::new(page(5));
    let (_, results) = concurrent(&source, 3);
    assert_eq!(source.inner.read_ids(), [101]);
    let results = results.lock().expect("results");
    let pages: Vec<&StoreEventDetails> = results
        .iter()
        .map(|r| r.as_ref().expect("a page"))
        .collect();
    assert_eq!(pages.len(), 3);
    assert!(pages.iter().all(|p| p.applicants == 5 && *p == pages[0]));
}

#[test]
fn test_a_failed_shared_read_reaches_every_caller_and_is_not_kept() {
    let source = Slow::new(Err(SourceError::Unreachable("TCG+ down".to_owned())));
    let (pages, results) = concurrent(&source, 2);
    assert_eq!(source.inner.read_ids(), [101]);
    let results = results.lock().expect("results");
    assert!(results.len() == 2 && results.iter().all(Result::is_err));
    assert!(pages.last_read(101).is_none());
    assert_eq!(pages.reads_under_way(), 0);
    source.inner.set(101, page(2)); // not kept as a failure: the next open reads again
    assert_eq!(pages.read(101).expect("a page").applicants, 2);
    assert_eq!(source.inner.read_ids(), [101, 101]);
}

/// A source that breaks (panics) once its read is under way and the others wait for it.
struct Broken {
    started: Barrier,
    release: Barrier,
}

impl StoreEventDetailSource for Broken {
    fn details(&self, _event_id: i64) -> Result<StoreEventDetails, SourceError> {
        self.started.wait();
        self.release.wait();
        panic!("a bug in the source");
    }
}

#[test]
fn unit_a_read_that_breaks_lets_the_waiting_ones_go_with_an_error() {
    let source = Arc::new(Broken {
        started: Barrier::new(2),
        release: Barrier::new(2),
    });
    let pages = Arc::new(StoreEventPages::new(
        source.clone(),
        Arc::new(FakeClock::new(start())),
    ));
    let leader = {
        let pages = Arc::clone(&pages);
        thread::spawn(move || pages.read(101))
    };
    source.started.wait();
    let waiter = {
        let pages = Arc::clone(&pages);
        thread::spawn(move || pages.read(101))
    };
    until_callers(&pages, 2);
    source.release.wait();
    assert!(leader.join().is_err(), "the leader's panic goes on up");
    let error = waiter
        .join()
        .expect("the waiter returns")
        .expect_err("the read broke");
    assert_eq!(error.to_string(), "TCG+ event 101: the read broke off");
    assert_eq!(pages.reads_under_way(), 0);
}
