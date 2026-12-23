/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.631414
+ Revised: 	2026/12/21 15:42:45.339365
*/

//! Ported from `tests/application/test_licence.py`, "the background checker": when it checks, its backoff, and
//! what it reports.

use super::activating::days;
use super::offline::advance;
use crate::checks::{BACKOFF, CheckedLicence, LONGEST_SLEEP, LicenceChecks};
use crate::licence::Licence;
use crate::online::LONGEST_PYTHON_WAIT;
use crate::online::LicenceCheckFailed;
use crate::ports::LicenceStoreError;
use crate::status::{LicenceKind, LicenceStatus};
use crate::testing::{CANONICAL, LicenceWorld};
use bounty_board_core::{StopSignal, log_capture::logs};
use serde_json::json;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

const HOUR: Duration = Duration::from_secs(3600);

/// A licence due for its check a day after its activation.
fn due() -> (LicenceWorld, Arc<Licence>) {
    let world = LicenceWorld::new();
    let licence = Arc::new(world.licensed());
    advance(&world, days(1));
    (world, licence)
}

#[test]
fn test_the_checker_checks_when_due_and_waits_until_the_next() {
    let (_world, licence) = due();
    assert_eq!(LicenceChecks::new(licence).run_once(), 24 * HOUR);
}

#[test]
fn test_the_checker_waits_while_nothing_is_due() {
    let world = LicenceWorld::new();
    let licence = Arc::new(world.licensed());
    advance(&world, jiff::SignedDuration::from_hours(6));
    assert_eq!(LicenceChecks::new(licence).run_once(), 18 * HOUR);
}

#[test]
fn test_the_checker_backs_off_after_failures() {
    let (world, licence) = due();
    world.server.go_down();
    let checks = LicenceChecks::new(licence);
    let waits: Vec<Duration> = (0..6).map(|_| checks.run_once()).collect();
    assert_eq!(
        waits,
        [
            BACKOFF[0], BACKOFF[1], BACKOFF[2], BACKOFF[3], BACKOFF[3], BACKOFF[3]
        ]
    );
    world.server.come_back();
    assert_eq!(checks.run_once(), 24 * HOUR);
    world.server.go_down();
    advance(&world, days(1));
    assert_eq!(
        checks.run_once(),
        BACKOFF[0],
        "a success starts the backoff over"
    );
}

#[test]
fn test_the_checker_waits_as_long_as_the_server_asks() {
    let (world, licence) = due();
    world
        .server
        .answer_next(429, Some(json!({"error": "rate_limited"})), Some(7200));
    assert_eq!(LicenceChecks::new(licence).run_once(), 2 * HOUR);
}

/// Every status a listener heard.
fn hearing(checks: &LicenceChecks) -> Arc<Mutex<Vec<LicenceKind>>> {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let ear = heard.clone();
    checks.subscribe(Arc::new(move |status: &LicenceStatus| {
        ear.lock().expect("heard").push(status.kind)
    }));
    heard
}

#[test]
fn test_the_checker_reports_only_a_change_of_kind() {
    let world = LicenceWorld::new();
    let licence = Arc::new(world.licensed());
    let checks = LicenceChecks::new(licence.clone());
    let heard = hearing(&checks);
    checks.set_reported(licence.status().kind);
    advance(&world, days(1));
    checks.run_once();
    assert!(
        heard.lock().expect("heard").is_empty(),
        "a renewed token is no change"
    );
    world
        .server
        .update_licence(CANONICAL, |record| record.revoked = true);
    advance(&world, days(1));
    checks.run_once();
    assert_eq!(*heard.lock().expect("heard"), [LicenceKind::Revoked]);
}

#[test]
fn test_a_failing_listener_doesnt_stop_the_checks() {
    let (_world, licence) = due();
    let checks = LicenceChecks::new(licence);
    checks.subscribe(Arc::new(|_: &LicenceStatus| panic!("listener bug")));
    let heard = hearing(&checks);
    checks.set_reported(LicenceKind::NeedsCheck);
    let (_, logged) = logs(|| checks.run_once());
    assert!(
        logged.contains("licence listener failed") && logged.contains("listener bug"),
        "{logged}"
    );
    assert_eq!(*heard.lock().expect("heard"), [LicenceKind::Licensed]);
}

/// A check in place of the licence's own.
type Check = Box<dyn Fn(&Licence) -> Result<LicenceStatus, LicenceCheckFailed> + Send + Sync>;
/// A wait in place of the stop flag's, and every wait it was asked for.
type Waits = (
    Arc<Mutex<Vec<Duration>>>,
    Box<dyn Fn(Duration) + Send + Sync>,
);

/// The licence, with its check replaced or watched.
struct Watched {
    licence: Arc<Licence>,
    check: Check,
}

impl CheckedLicence for Watched {
    fn status(&self) -> LicenceStatus {
        self.licence.status()
    }

    fn time_until_due(&self) -> Duration {
        self.licence.time_until_due()
    }

    fn check(&self) -> Result<LicenceStatus, LicenceCheckFailed> {
        (self.check)(&self.licence)
    }

    fn save_time_seen(&self) -> Result<(), LicenceStoreError> {
        self.licence.save_time_seen()
    }
}

#[test]
fn test_a_bug_in_a_check_is_logged_and_tried_again_later() {
    let (_world, licence) = due();
    let broken = Watched {
        licence,
        check: Box::new(|_| panic!("division by zero")),
    };
    let (wait, logged) = logs(|| LicenceChecks::new(Arc::new(broken)).run_once());
    assert_eq!(wait, BACKOFF[3]);
    assert!(logged.contains("division by zero"), "{logged}");
}

#[test]
fn unit_the_checker_wakes_every_ten_minutes() {
    assert_eq!(LONGEST_SLEEP, Duration::from_secs(10 * 60));
}

#[test]
fn regression_a_next_check_past_the_last_moment_is_an_unexpected_failure() {
    // Python's time_until_due overflows there: the checker logs it and waits the longest backoff.
    let world = LicenceWorld::new();
    let licence = Arc::new(world.licensed());
    licence.lock().state.last_check = Some(jiff::Timestamp::MAX);
    let checks = LicenceChecks::new(licence);
    let (wait, logged) = logs(|| checks.run_once());
    assert_eq!(wait, BACKOFF[3]);
    assert!(
        logged.contains("licence check failed unexpectedly: date value out of range"),
        "{logged}"
    );
}

#[test]
fn regression_a_wait_past_pythons_longest_is_an_unexpected_failure() {
    // Python's _retry_after overflows timedelta there: the checker logs it, tries again after the longest
    // backoff and doesn't count it as a failed check.
    let (world, licence) = due();
    world.server.answer_next(
        429,
        Some(json!({"error": "rate_limited"})),
        Some(LONGEST_PYTHON_WAIT + 1),
    );
    let checks = LicenceChecks::new(licence);
    let (wait, logged) = logs(|| checks.run_once());
    assert_eq!(wait, BACKOFF[3]);
    assert!(
        logged.contains("licence check failed unexpectedly"),
        "{logged}"
    );
    assert!(
        logged.contains("days=1000000000; must have magnitude <= 999999999"),
        "{logged}"
    );
    world.server.go_down();
    assert_eq!(checks.run_once(), BACKOFF[0], "not counted as a failure");
    world.server.come_back();
    world.server.answer_next(
        429,
        Some(json!({"error": "rate_limited"})),
        Some(LONGEST_PYTHON_WAIT),
    );
    assert_eq!(
        checks.run_once(),
        Duration::from_secs(LONGEST_PYTHON_WAIT),
        "the longest Python holds is waited"
    );
}

#[test]
fn test_a_time_seen_that_cant_be_saved_is_logged() {
    let world = LicenceWorld::new();
    world.store.fail_saves();
    let licence = Arc::new(world.licence());
    licence.status(); // a time seen, not saved yet
    let (_, logged) = logs(|| LicenceChecks::new(licence).run_once());
    assert!(logged.contains("couldn't save the time seen"), "{logged}");
}

/// A wait that records how long it was asked to sleep, and stops the checks after `rounds`.
fn waits(stop: &StopSignal, rounds: usize) -> Waits {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (record, stop) = (seen.clone(), stop.clone());
    let wait = move |wait: Duration| {
        let mut record = record.lock().expect("waits");
        record.push(wait);
        if record.len() >= rounds {
            stop.set();
        }
    };
    (seen, Box::new(wait))
}

#[test]
fn test_the_checker_thread_starts_checks_and_stops() {
    let (_world, licence) = due();
    let stop = StopSignal::new();
    let (seen, wait) = waits(&stop, 2);
    let checks = LicenceChecks::with_wait(licence, stop, wait);
    checks.start().expect("started");
    assert!(checks.ended_within(Duration::from_secs(5)));
    assert_eq!(
        seen.lock().expect("waits")[0],
        Duration::from_secs(600),
        "it wakes at least every ten minutes"
    );
    checks.stop(Duration::from_secs(5));
    assert!(checks.stop_signal().is_set());
}

#[test]
fn test_stopping_a_checker_that_never_started_is_fine() {
    let licence = Arc::new(LicenceWorld::new().licence());
    let (_, logged) = logs(|| LicenceChecks::new(licence).stop(Duration::from_secs(1)));
    assert!(logged.is_empty(), "{logged}");
}

#[test]
fn test_a_checker_that_wont_stop_is_logged() {
    let checks = LicenceChecks::new(Arc::new(LicenceWorld::new().licence()));
    let (hold, held) = mpsc::channel::<()>();
    let (_ended, ended) = mpsc::channel();
    let thread = thread::spawn(move || {
        let _ = held.recv();
    });
    checks.adopt(thread, ended);
    let (_, logged) = logs(|| checks.stop(Duration::from_millis(10)));
    hold.send(()).expect("the held thread listens");
    assert!(logged.contains("did not stop"), "{logged}");
}

#[test]
fn unit_a_thread_that_panicked_is_logged_when_joined() {
    let checks = LicenceChecks::new(Arc::new(LicenceWorld::new().licence()));
    let (sender, ended) = mpsc::channel::<()>();
    let thread = thread::spawn(|| panic!("the checker broke"));
    drop(sender);
    checks.adopt(thread, ended);
    let (_, logged) = logs(|| checks.stop(Duration::from_secs(1)));
    assert!(logged.contains("the checker broke"), "{logged}");
}

#[test]
fn regression_a_failed_check_is_not_tried_again_before_its_wait_is_over() {
    // The checker wakes every ten minutes to save the time seen, and each wake asked the server again: the
    // one-hour backoff and the server's own Retry-After were cut to ten minutes.
    let (world, licence) = due();
    world
        .server
        .answer_next(429, Some(json!({"error": "rate_limited"})), Some(3600));
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = asked.clone();
    let watched = Watched {
        licence,
        check: Box::new(move |licence| {
            counter.fetch_add(1, Ordering::Relaxed);
            licence.check()
        }),
    };
    let stop = StopSignal::new();
    let (seen, wait) = waits(&stop, 6);
    LicenceChecks::with_wait(Arc::new(watched), stop, wait).run();
    assert_eq!(
        asked.load(Ordering::Relaxed),
        1,
        "one request in the hour the server asked for"
    );
    assert_eq!(*seen.lock().expect("waits"), [Duration::from_secs(600); 6]);
}

#[test]
fn lifecycle_stopping_wakes_a_checker_asleep() {
    let world = LicenceWorld::new();
    let checks = LicenceChecks::new(Arc::new(world.licensed()));
    checks.start().expect("started");
    thread::sleep(Duration::from_millis(300)); // asleep after its first round
    checks.stop(Duration::from_secs(10));
    assert!(checks.stop_signal().is_set());
}

#[test]
fn unit_the_checks_and_the_licence_say_what_they_were_given() {
    let world = LicenceWorld::new();
    let config = crate::testing::licence_config();
    let licence = Arc::new(world.licence_with(config.clone()));
    assert_eq!(*licence.config(), config);
    let ports = world.ports();
    assert!(Arc::ptr_eq(&licence.ports().store, &ports.store));
    assert!(Arc::ptr_eq(&licence.ports().server, &ports.server));
    let checked: Arc<dyn CheckedLicence> = licence.clone();
    assert!(Arc::ptr_eq(
        LicenceChecks::new(checked.clone()).licence(),
        &checked
    ));
}
