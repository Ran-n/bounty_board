/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.014326
+ Revised: 	2026/12/15 15:07:07.014326
*/

//! `tests/adapters/tcg_plus/test_details.py`, its cases on concurrent master data reads: one read at a time,
//! outside the lock, shared by whoever needs it, and never left in flight by a bug.

use crate::details::TcgPlusEventDetails;
use crate::reader::PageReader;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MASTER_TEXT: &str =
    r#"{"success": {"game_format": {"226": {"id": 226, "format_name": "Standard"}}}}"#;

/// What the gated master data read ends with.
#[derive(Clone, Copy)]
enum Ending {
    Answer,
    Fail,
    Panic,
}

/// A page reader whose master data read waits for `release` (`started` says it began).
struct GatedMaster {
    started: (Mutex<bool>, Condvar),
    released: (Mutex<bool>, Condvar),
    ending: Mutex<Ending>,
    reads: AtomicUsize,
}

impl GatedMaster {
    fn new(ending: Ending) -> Arc<Self> {
        Arc::new(Self {
            started: (Mutex::new(false), Condvar::new()),
            released: (Mutex::new(false), Condvar::new()),
            ending: Mutex::new(ending),
            reads: AtomicUsize::new(0),
        })
    }

    fn wait_started(&self) {
        let (flag, signal) = &self.started;
        let started = signal
            .wait_timeout_while(flag.lock().expect("started"), Duration::from_secs(5), |s| {
                !*s
            })
            .expect("started");
        assert!(*started.0, "the read never started");
    }

    fn release(&self) {
        *self.released.0.lock().expect("released") = true;
        self.released.1.notify_all();
    }
}

impl PageReader for GatedMaster {
    fn fetch(&self, _url: &str) -> Result<String, SourceError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        *self.started.0.lock().expect("started") = true;
        self.started.1.notify_all();
        let released = {
            let (flag, signal) = &self.released;
            let waited = signal.wait_timeout_while(
                flag.lock().expect("released"),
                Duration::from_secs(5),
                |r| !*r,
            );
            *waited.expect("released").0
        };
        assert!(released, "the test never released the read");
        let ending = *self.ending.lock().expect("ending");
        match ending {
            Ending::Answer => Ok(MASTER_TEXT.to_owned()),
            Ending::Fail => Err(SourceError::Unreachable("down".to_owned())),
            Ending::Panic => panic!("a bug in the read"),
        }
    }
}

fn details(reader: &Arc<GatedMaster>) -> Arc<TcgPlusEventDetails> {
    Arc::new(TcgPlusEventDetails::at(
        reader.clone(),
        "https://tcg.test/api",
        Arc::new(Instant::now),
    ))
}

type Results = Arc<Mutex<Vec<Vec<String>>>>;

/// What every reader thread logged at WARN and above.
static LOGS: Mutex<String> = Mutex::new(String::new());

fn in_thread(pages: &Arc<TcgPlusEventDetails>, ids: Vec<i64>, results: &Results) -> JoinHandle<()> {
    let (pages, results) = (Arc::clone(pages), Arc::clone(results));
    thread::spawn(move || {
        let (names, logs) = logs_at(tracing::Level::WARN, || pages.format_names(&ids));
        LOGS.lock().expect("logs").push_str(&logs);
        results.lock().expect("results").push(names);
    })
}

fn join(threads: Vec<JoinHandle<()>>) {
    for thread in threads {
        thread.join().expect("a reader");
    }
}

#[test]
fn regression_a_slow_master_read_does_not_hold_up_a_page_whose_formats_are_known() {
    // the master data was read while holding the lock, so every other details() call queued behind it
    let reader = GatedMaster::new(Ending::Answer);
    let pages = details(&reader);
    pages.know_formats(HashMap::from([(10, "Known".to_owned())]));
    let results = Results::default();
    let first = in_thread(&pages, vec![226], &results);
    reader.wait_started();
    assert_eq!(
        pages.format_names(&[10]),
        ["Known"],
        "returns while the read is still waiting"
    );
    assert!(results.lock().expect("results").is_empty());
    reader.release();
    join(vec![first]);
    assert_eq!(
        *results.lock().expect("results"),
        [vec!["Standard".to_owned()]]
    );
}

#[test]
fn regression_callers_needing_the_master_data_share_one_read() {
    let reader = GatedMaster::new(Ending::Answer);
    let pages = details(&reader);
    let results = Results::default();
    let mut threads = vec![in_thread(&pages, vec![226], &results)];
    reader.wait_started();
    threads.extend((0..4).map(|_| in_thread(&pages, vec![226], &results)));
    reader.release();
    join(threads);
    assert_eq!(
        *results.lock().expect("results"),
        vec![vec!["Standard".to_owned()]; 5]
    );
    assert_eq!(reader.reads.load(Ordering::SeqCst), 1);
}

#[test]
fn test_a_waiting_caller_does_not_read_again_after_the_read_failed() {
    let reader = GatedMaster::new(Ending::Fail);
    let pages = details(&reader);
    let results = Results::default();
    let mut threads = vec![in_thread(&pages, vec![226], &results)];
    reader.wait_started();
    threads.push(in_thread(&pages, vec![226], &results));
    thread::sleep(Duration::from_millis(100)); // the second caller waits for the read under way
    reader.release();
    join(threads);
    let logs = LOGS.lock().expect("logs").clone();
    assert_eq!(
        *results.lock().expect("results"),
        [Vec::<String>::new(), Vec::new()]
    );
    assert_eq!(
        reader.reads.load(Ordering::SeqCst),
        1,
        "the back-off applies to the waiter too"
    );
    assert_eq!(
        logs.matches("TCG+ format names unreadable").count(),
        1,
        "{logs}"
    );
}

#[test]
fn test_a_waiting_caller_reads_for_its_own_unknown_format() {
    let reader = GatedMaster::new(Ending::Answer);
    let pages = details(&reader);
    let results = Results::default();
    let mut threads = vec![in_thread(&pages, vec![226], &results)];
    reader.wait_started();
    threads.push(in_thread(&pages, vec![999], &results));
    thread::sleep(Duration::from_millis(100));
    reader.release();
    join(threads);
    let mut results = results.lock().expect("results").clone();
    results.sort();
    assert_eq!(results, [Vec::new(), vec!["Standard".to_owned()]]);
    assert_eq!(
        reader.reads.load(Ordering::SeqCst),
        2,
        "999 was not among what the first read asked about"
    );
}

#[test]
fn test_a_read_that_breaks_on_a_bug_lets_the_waiting_ones_go() {
    let reader = GatedMaster::new(Ending::Panic);
    let pages = details(&reader);
    reader.release();
    let broken = catch_unwind(AssertUnwindSafe(|| pages.format_names(&[226])));
    assert!(broken.is_err(), "the bug goes on up");
    assert!(!pages.reading_master());
    *reader
        .ending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Ending::Answer;
    assert_eq!(pages.format_names(&[226]), ["Standard"]);
}
