/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/27 11:32:43.530753
+ Revised: 	2026/12/27 12:27:42.851711
*/

//! `UpdateWatch`: a check seconds after the start, the next ones when due, the listeners told, a bug survived.

use crate::{
    checker::UpdateChecker,
    ports::ReleaseFeed,
    release::Release,
    testing::{FakeReleaseFeed, Gate, release},
    watch::{FIRST_CHECK_DELAY, UpdateWatch},
};
use bounty_board_core::{SourceError, log_capture::logs_at, testing::FakeClock};
use bounty_board_settings::{SettingsRepository, testing::FakeSettings};
use jiff::ToSpan;
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tracing::Level;

const TICK: Duration = Duration::from_millis(10);

struct World {
    feed: Arc<FakeReleaseFeed>,
    settings: Arc<FakeSettings>,
    clock: FakeClock,
    checker: Arc<UpdateChecker>,
    watch: Arc<UpdateWatch>,
}

fn world() -> World {
    let feed = Arc::new(FakeReleaseFeed::answering(release("0.17.0")));
    let (settings, clock) = (Arc::new(FakeSettings::default()), FakeClock::default());
    let checker = checker(feed.clone(), &settings, &clock);
    World {
        watch: Arc::new(UpdateWatch::new(checker.clone(), TICK)),
        feed,
        settings,
        clock,
        checker,
    }
}

fn checker(
    feed: Arc<dyn ReleaseFeed>,
    settings: &Arc<FakeSettings>,
    clock: &FakeClock,
) -> Arc<UpdateChecker> {
    let clock = Arc::new(clock.clone());
    Arc::new(UpdateChecker::new(feed, settings.clone(), "0.16.1", clock))
}

#[test]
fn unit_every_start_checks_seconds_after_it_and_tells_the_listeners() {
    let w = world();
    let told = Gate::default();
    let (heard, checker) = (told.clone(), w.checker.clone());
    w.watch.subscribe(move || {
        assert!(checker.status().offered.is_some(), "told once it is known");
        heard.open();
    });
    let began = Instant::now();
    w.watch.start().unwrap();
    assert!(told.wait(Duration::from_secs(10)), "nobody was told");
    assert!(
        began.elapsed() >= FIRST_CHECK_DELAY,
        "the window comes first"
    );
    w.watch.stop();
    assert_eq!(w.feed.calls(), 1);
    assert_eq!(FIRST_CHECK_DELAY, Duration::from_secs(2));
}

#[test]
fn unit_an_open_app_looks_again_every_hour_and_not_before() {
    let w = world();
    let told = Arc::new(AtomicUsize::new(0));
    let count = told.clone();
    w.watch.subscribe(move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    w.watch.look();
    w.watch.look();
    assert_eq!((w.feed.calls(), told.load(Ordering::SeqCst)), (1, 1));
    w.clock.advance(1.hour());
    w.watch.look();
    assert_eq!((w.feed.calls(), told.load(Ordering::SeqCst)), (2, 2));
}

/// An installed copy that fetches its own setup asks the forges at the start too; when it was first, nothing was due
/// for the watch, and the window never heard of the version.
#[test]
fn regression_a_check_made_elsewhere_is_told_too() {
    let w = world();
    let told = Arc::new(AtomicUsize::new(0));
    let count = told.clone();
    w.watch.subscribe(move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    w.checker.check();
    w.watch.look();
    w.watch.look();
    assert_eq!((w.feed.calls(), told.load(Ordering::SeqCst)), (1, 1));
}

#[test]
fn unit_with_the_switch_off_the_watch_asks_nobody() {
    let w = world();
    w.settings.update(&mut |s| s.updates.check = false).unwrap();
    w.watch.look();
    assert_eq!(w.feed.calls(), 0);
}

#[test]
fn lifecycle_a_watch_stopped_before_its_first_check_makes_none() {
    let w = world();
    w.watch.stop();
    w.watch.run_to_the_end();
    assert_eq!(w.feed.calls(), 0);
}

/// A feed whose read is a bug.
struct BrokenFeed(AtomicUsize);

impl ReleaseFeed for BrokenFeed {
    fn name(&self) -> &'static str {
        "broken"
    }

    fn latest(&self) -> Result<Release, SourceError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        panic!("a bug in the feed")
    }
}

#[test]
fn unit_a_bug_in_a_check_is_logged_and_tried_again_like_a_failure() {
    let feed = Arc::new(BrokenFeed(AtomicUsize::new(0)));
    let clock = FakeClock::default();
    let checker = checker(feed.clone(), &Arc::new(FakeSettings::default()), &clock);
    let watch = UpdateWatch::new(checker, TICK);
    let ((), log) = logs_at(Level::ERROR, || {
        watch.look();
        watch.look();
    });
    assert!(
        log.contains("failed unexpectedly: a bug in the feed"),
        "{log}"
    );
    assert_eq!(feed.0.load(Ordering::SeqCst), 1, "not at every tick");
    clock.advance(15.minutes());
    logs_at(Level::ERROR, || watch.look());
    assert_eq!(feed.0.load(Ordering::SeqCst), 2);
}
