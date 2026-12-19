/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.232706
+ Revised: 	2026/12/19 23:21:46.274915
*/

//! The scheduler's background lookups (Python's `tests/application/test_services_misc.py`, lookups part, and the
//! two scheduler tests of `test_store_entries.py`): side by side, one failing alone, one round at a time, waited
//! for, the TCG+ entries among them.

use super::board::seed;
use super::scheduler::told;
use super::support::{Barrier, WAIT, only};
use super::world::World;
use crate::scheduler::{Lookup, Lookups};
use bounty_board_core::events::Regional;
use bounty_board_core::geo::Coordinates;
use bounty_board_core::log_capture::logs;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::testing::regional;
use bounty_board_settings::SecretVault;
use bounty_board_settings::ports::{tcg_plus_account, tcg_plus_token};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Counts the times a hung lookup ran; it waits for `release`.
#[derive(Default)]
pub struct Hung {
    pub runs: AtomicUsize,
    pub started: StopSignal,
    pub release: StopSignal,
}

impl Hung {
    /// The venue lookup replaced by this hung one.
    pub fn in_geocoding(w: &World) -> Arc<Self> {
        let hung = Arc::new(Self::default());
        let it = hung.clone();
        w.geocoding_switch.replace(move |_| {
            it.runs.fetch_add(1, Ordering::SeqCst);
            it.started.set();
            it.release.wait(WAIT);
            Ok(0)
        });
        hung
    }

    pub fn runs(&self) -> usize {
        self.runs.load(Ordering::SeqCst)
    }
}

#[test]
fn test_background_lookups_locate_venues_then_read_ticket_pages() {
    let w = World::new();
    let porto = Regional {
        venue: "Porto, Portugal".to_owned(),
        link: "https://t.test/porto".to_owned(),
        ..regional()
    };
    seed(&w, &[porto]);
    w.geocoder.place("Porto, Portugal", (41.15, -8.61), "");
    w.ticket_pages
        .set("https://t.test/porto", "Regional ticket €38");
    let changed = told(&w);
    w.scheduler.start_lookups();
    assert!(w.scheduler.wait_for_lookups(WAIT));
    let view = only(w.board.regionals().unwrap());
    assert_eq!(view.coordinates, Some(Coordinates::new(41.15, -8.61)));
    assert_eq!(view.price.unwrap().money.unwrap().label(), "€38");
    assert!(changed.is_set());
}

fn price_of_the_one(w: &World) -> String {
    let view = only(w.board.regionals().unwrap());
    view.price.unwrap().money.unwrap().label()
}

#[test]
fn test_a_failing_lookup_does_not_stop_the_next_one() {
    let w = World::new();
    seed(
        &w,
        &[Regional {
            link: "https://t.test/a".to_owned(),
            ..regional()
        }],
    );
    w.ticket_pages.set("https://t.test/a", "Price €30");
    w.geocoding_switch.replace(|_| panic!("geocoder exploded"));
    let (ended, log) = logs(|| {
        w.scheduler.start_lookups();
        w.scheduler.wait_for_lookups(WAIT)
    });
    assert!(ended);
    assert_eq!(price_of_the_one(&w), "€30");
    assert!(
        log.contains("venue geocoding failed: geocoder exploded"),
        "{log}"
    );
}

#[test]
fn unit_the_schedulers_own_lookups_start_between_the_first_and_the_others() {
    let called = Arc::new(Mutex::new(Vec::new()));
    let note = |name: &'static str| {
        let called = called.clone();
        move |_: &StopSignal| {
            called.lock().unwrap().push(name);
            Ok(0)
        }
    };
    let lookups = Lookups {
        first: vec![Lookup::new("entries", note("entries"))],
        geocoding: Arc::new(note("venues")),
        prices: Arc::new(note("prices")),
        pictures: Arc::new(note("pictures")),
        also: vec![Lookup::new("more", note("more"))],
    };
    let ordered = lookups.in_order();
    let names: Vec<&str> = ordered.iter().map(|l| l.name.as_str()).collect();
    let expected = [
        "entries",
        "venue geocoding",
        "ticket prices",
        "prize pictures",
        "more",
    ];
    assert_eq!(names, expected);
    for lookup in &ordered {
        assert_eq!((lookup.run)(&StopSignal::new()), Ok(0));
    }
    let called = called.lock().unwrap();
    assert_eq!(
        *called,
        ["entries", "venues", "prices", "pictures", "more"],
        "each name runs its own"
    );
}

#[test]
fn test_wait_for_lookups_returns_true_once_they_finish() {
    let w = World::new();
    seed(
        &w,
        &[Regional {
            link: "https://t.test/a".to_owned(),
            ..regional()
        }],
    );
    w.ticket_pages.set("https://t.test/a", "Price €30");
    w.scheduler.start_lookups();
    assert!(w.scheduler.wait_for_lookups(WAIT));
    assert_eq!(price_of_the_one(&w), "€30"); // finished before returning
}

#[test]
fn test_wait_for_lookups_without_a_thread_is_true() {
    let w = World::new();
    assert!(w.scheduler.wait_for_lookups(Duration::ZERO));
}

#[test]
fn test_wait_for_lookups_times_out_on_a_hung_lookup() {
    let w = World::new();
    let hung = Hung::in_geocoding(&w);
    w.scheduler.start_lookups();
    let entered = hung.started.wait(WAIT);
    let timed_out = !w.scheduler.wait_for_lookups(Duration::from_millis(50));
    hung.release.set();
    assert!(entered && timed_out);
    assert!(w.scheduler.wait_for_lookups(WAIT));
}

#[test]
fn test_background_lookups_run_side_by_side() {
    // A slow lookup (bot-walled ticket pages) holds back no other: here each waits for the other.
    let w = World::new();
    let barrier = Arc::new(Barrier::new(2));
    let (one, other) = (barrier.clone(), barrier.clone());
    w.geocoding_switch.replace(move |_| {
        one.wait();
        Ok(0)
    });
    w.prices_switch.replace(move |_| {
        other.wait();
        Ok(0)
    });
    w.scheduler.start_lookups();
    assert!(w.scheduler.wait_for_lookups(Duration::from_secs(10)));
    assert!(!barrier.broken());
}

#[test]
fn test_lookups_already_running_are_not_started_twice() {
    let w = World::new();
    let hung = Hung::in_geocoding(&w);
    w.scheduler.start_lookups();
    let entered = hung.started.wait(WAIT);
    let running = w.scheduler.lookup_threads();
    w.scheduler.start_lookups();
    let (threads, runs) = (w.scheduler.lookup_threads(), hung.runs());
    hung.release.set();
    assert!(entered && threads == running && runs == 1);
    assert!(w.scheduler.wait_for_lookups(WAIT));
}

// ---------------------------------------------------------------- the TCG+ entries among the lookups

/// Ran (player 1) signed in as token-1, Ana (player 2) not: Python's `signed_in` and `two`.
fn signed_in(w: &World) -> i64 {
    let ran = w.players.add().unwrap().id.expect("saved");
    w.players.add().unwrap();
    w.vault.set(&tcg_plus_token(ran), "token-1").unwrap();
    let account = serde_json::json!({"name": "Ran", "id": "bnid-1"}).to_string();
    w.vault.set(&tcg_plus_account(ran), &account).unwrap();
    w.tcg_plus
        .with(|s| s.entries.insert("bnid-1".to_owned(), BTreeSet::from([5])));
    ran
}

#[test]
fn test_the_scheduler_refreshes_entries_in_its_lookups() {
    let w = World::new();
    let ran = signed_in(&w);
    let seen = told(&w);
    w.scheduler.start_lookups();
    assert!(w.scheduler.wait_for_lookups(Duration::from_secs(10)));
    assert!(w.entries.entered(ran, 5) == Some(true) && seen.is_set());
}

#[test]
fn regression_entries_are_read_while_the_slow_lookups_still_run() {
    // After a restart the entries waited ~70 s behind bot-walled ticket pages, so the Stores tab's registered
    // filter showed nothing meanwhile. The lookups now run side by side: a lookup still busy holds nothing back.
    let w = World::new();
    let ran = signed_in(&w);
    let known = Arc::new(Mutex::new(Vec::new()));
    let (entries, seen) = (w.entries.clone(), known.clone());
    w.geocoding_switch.replace(move |_| {
        for _ in 0..100 {
            if entries.entered(ran, 5) == Some(true) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        seen.lock()
            .unwrap()
            .push(entries.entered(ran, 5) == Some(true));
        Ok(0)
    });
    w.scheduler.start_lookups();
    assert!(w.scheduler.wait_for_lookups(Duration::from_secs(10)));
    assert_eq!(*known.lock().unwrap(), [true]);
}
