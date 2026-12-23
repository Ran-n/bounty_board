/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.348578
+ Revised: 	2026/12/16 00:08:22.127115
*/

//! `UpdateChecker` across threads: one check at a time, and a check that fails on a bug still ends.

use crate::{
    checker::UpdateChecker,
    ports::ReleaseFeed,
    release::Release,
    testing::{Gate, release},
};
use bounty_board_core::{
    SourceError,
    testing::{FakeClock, start},
};
use bounty_board_settings::testing::FakeSettings;
use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

/// A feed that waits at a gate, recording which thread asked.
struct SlowFeed {
    asked: Gate,
    release_it: Gate,
    calls: Mutex<Vec<String>>,
}

impl ReleaseFeed for SlowFeed {
    fn name(&self) -> &'static str {
        "slow"
    }

    fn latest(&self) -> Result<Release, SourceError> {
        let name = thread::current().name().unwrap_or_default().to_owned();
        self.calls.lock().unwrap().push(name);
        self.asked.open();
        self.release_it.wait(Duration::from_secs(5));
        Ok(release("0.17.0"))
    }
}

#[test]
fn test_checking_shows_while_the_feed_is_asked_and_checks_run_one_at_a_time() {
    let feed = Arc::new(SlowFeed {
        asked: Gate::default(),
        release_it: Gate::default(),
        calls: Mutex::new(Vec::new()),
    });
    let settings = Arc::new(FakeSettings::default());
    let checker = Arc::new(UpdateChecker::new(
        feed.clone(),
        settings,
        "0.16.1",
        Arc::new(FakeClock::default()),
    ));
    let run = |name: &str| {
        let checker = checker.clone();
        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || drop(checker.check()))
            .unwrap()
    };
    let first = run("first");
    assert!(
        feed.asked.wait(Duration::from_secs(5)),
        "the feed was never asked"
    );
    assert!(checker.status().checking);
    let second = run("second");
    thread::sleep(Duration::from_millis(200));
    assert_eq!(
        *feed.calls.lock().unwrap(),
        ["first"],
        "the second waits for the first to end"
    );
    feed.release_it.open();
    first.join().unwrap();
    second.join().unwrap();
    assert_eq!(*feed.calls.lock().unwrap(), ["first", "second"]);
    assert!(!checker.status().checking);
}

/// A feed whose read is a bug.
struct BrokenFeed;

impl ReleaseFeed for BrokenFeed {
    fn name(&self) -> &'static str {
        "broken"
    }

    fn latest(&self) -> Result<Release, SourceError> {
        panic!("a bug in the feed")
    }
}

#[test]
fn regression_a_check_that_panics_still_ends_and_records_when_it_ran() {
    let settings = Arc::new(FakeSettings::default());
    let checker = Arc::new(UpdateChecker::new(
        Arc::new(BrokenFeed),
        settings,
        "0.16.1",
        Arc::new(FakeClock::default()),
    ));
    let asking = checker.clone();
    assert!(thread::spawn(move || asking.check()).join().is_err());
    let status = checker.status();
    assert!(!status.checking && status.checked_at == Some(start()));
}
