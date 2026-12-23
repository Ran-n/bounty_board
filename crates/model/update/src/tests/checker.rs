/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.268872
+ Revised: 	2026/12/22 15:35:58.216912
*/

//! `UpdateChecker`: when the automatic check is due, what it offers (following Skip live), and its failures kept
//! in the status, logged, never raised (`tests/application/test_updates.py`, first half).

use crate::{
    checker::{UPDATE_CHECK_EVERY, UPDATE_RETRY_AFTER, UpdateChecker},
    testing::{FakeReleaseFeed, Files, release, release_with},
    version::Version,
};
use bounty_board_core::{
    SourceError,
    log_capture::logs_at,
    testing::{FakeClock, start},
};
use bounty_board_settings::{SettingsRepository, testing::FakeSettings};
use jiff::{SignedDuration, ToSpan};
use std::sync::Arc;
use tracing::Level;

struct World {
    feed: Arc<FakeReleaseFeed>,
    settings: Arc<FakeSettings>,
    clock: FakeClock,
    checker: UpdateChecker,
}

fn world() -> World {
    world_running("0.16.1")
}

fn world_running(version: &str) -> World {
    let feed = Arc::new(FakeReleaseFeed::answering(release("0.17.0")));
    let settings = Arc::new(FakeSettings::default());
    let clock = FakeClock::default();
    let checker = UpdateChecker::new(
        feed.clone(),
        settings.clone(),
        version,
        Arc::new(clock.clone()),
    );
    World {
        feed,
        settings,
        clock,
        checker,
    }
}

fn skip(settings: &FakeSettings, version: &str) {
    settings
        .update(&mut |s| s.updates.skipped = version.to_owned())
        .unwrap();
}

fn now(clock: &FakeClock) -> jiff::Timestamp {
    bounty_board_core::Clock::now(clock)
}

#[test]
fn test_due_at_start_not_right_after_a_check_and_again_after_24_hours() {
    let w = world();
    assert!(w.checker.due(now(&w.clock)));
    w.checker.check();
    assert!(!w.checker.due(now(&w.clock)));
    w.clock.advance(23.hours().minutes(59));
    assert!(!w.checker.due(now(&w.clock)));
    w.clock.advance(1.minute());
    assert!(w.checker.due(now(&w.clock)));
    assert_eq!(UPDATE_CHECK_EVERY, SignedDuration::from_hours(24));
}

#[test]
fn test_with_the_switch_off_nothing_is_due() {
    let w = world();
    w.settings.update(&mut |s| s.updates.check = false).unwrap();
    assert!(!w.checker.due(now(&w.clock)));
}

#[test]
fn test_a_newer_release_is_offered() {
    let w = world();
    let status = w.checker.check();
    assert_eq!(status.offered, status.latest);
    assert_eq!(
        status.offered.as_ref().unwrap().version,
        Version::new(0, 17, 0)
    );
    assert!(status.newer && !status.skipped());
    assert!(status.error.is_none() && status.checked_at == Some(start()));
}

#[test]
fn test_an_unsigned_newer_release_is_announced_as_no_build_and_never_offered() {
    let w = world();
    w.feed.set(Ok(release_with("0.17.0", Files::Unsigned)));
    let (status, logs) = logs_at(Level::INFO, || w.checker.check());
    assert!(status.offered.is_none());
    assert_eq!(
        status
            .no_build
            .as_ref()
            .map(|r| r.version.to_string())
            .as_deref(),
        Some("0.17.0")
    );
    assert!(status.newer && !status.skipped());
    assert!(
        logs.contains("release 0.17.0 has no signed build yet"),
        "{logs}"
    );
    w.feed.set(Ok(release("0.17.0")));
    let status = w.checker.check();
    assert!(status.offered.is_some() && status.no_build.is_none());
}

#[test]
fn test_the_same_or_an_older_release_offers_nothing() {
    for latest in ["0.16.1", "0.16.0"] {
        let w = world();
        w.feed.set(Ok(release(latest)));
        let status = w.checker.check();
        assert!(
            status.offered.is_none() && !status.newer && !status.skipped(),
            "{latest}"
        );
    }
}

#[test]
fn test_skipping_after_a_check_hides_the_offer_without_a_new_check() {
    let w = world();
    w.checker.check();
    skip(&w.settings, "0.17.0");
    let status = w.checker.status();
    assert!(status.offered.is_none() && status.skipped() && w.feed.calls() == 1);
    skip(&w.settings, "");
    assert!(w.checker.status().offered.is_some());
}

#[test]
fn test_a_release_newer_than_the_skipped_one_is_offered_again() {
    let w = world();
    skip(&w.settings, "0.17.0");
    w.feed.set(Ok(release("0.18.0")));
    assert_eq!(
        w.checker.check().offered.unwrap().version,
        Version::new(0, 18, 0)
    );
}

#[test]
fn test_with_the_running_version_unknown_any_release_is_offered() {
    let w = world_running("unknown");
    assert!(w.checker.check().offered.is_some());
    assert_eq!(w.checker.current_version(), "unknown");
}

#[test]
fn test_a_feed_error_is_kept_and_logged_and_the_last_release_stays() {
    let w = world();
    w.checker.check();
    let text = "https://api.test: HTTP 403 Forbidden";
    w.feed.set(Err(SourceError::Unreachable(text.to_owned())));
    w.clock.advance(24.hours());
    let (status, logs) = logs_at(Level::WARN, || w.checker.check());
    assert!(
        matches!(&status.error, Some(SourceError::Unreachable(kept)) if kept == text),
        "the very error, of the same kind: {:?}",
        status.error
    );
    assert_eq!(status.latest.unwrap().version, Version::new(0, 17, 0));
    assert!(status.offered.is_some() && status.checked_at == Some(now(&w.clock)));
    assert_eq!(logs.lines().count(), 1, "{logs}");
    assert!(
        logs.contains("WARN") && logs.contains("bounty_board::update"),
        "{logs}"
    );
    assert!(logs.contains("HTTP 403 Forbidden"), "{logs}");
}

#[test]
fn unit_a_feed_error_of_every_kind_is_kept_as_it_is() {
    let refusal = SourceError::refused("rate limited");
    let errors = [
        SourceError::Unreachable("same text".to_owned()),
        SourceError::Layout("same text".to_owned()),
        SourceError::Missing("same text".to_owned()),
        SourceError::SignedOut("same text".to_owned()),
        refusal.clone(),
    ];
    for error in errors {
        let w = world();
        w.feed.set(Err(error.clone()));
        let kept = w.checker.check().error.expect("the error is kept");
        assert_eq!(
            std::mem::discriminant(&kept),
            std::mem::discriminant(&error),
            "{error:?}"
        );
        assert_eq!(kept.to_string(), error.to_string());
        if let (SourceError::Refused(kept), SourceError::Refused(sent)) = (&kept, &refusal) {
            assert!(Arc::ptr_eq(kept, sent), "the very refusal, not a copy");
        }
    }
}

#[test]
fn regression_a_failed_check_comes_due_again_after_an_hour_not_a_day() {
    let w = world();
    w.feed
        .set(Err(SourceError::Unreachable("offline".to_owned())));
    w.checker.check();
    w.clock.advance(59.minutes());
    assert!(!w.checker.due(now(&w.clock)));
    w.clock.advance(1.minute());
    assert!(
        w.checker.due(now(&w.clock)),
        "a failed check is retried after an hour"
    );
    assert_eq!(UPDATE_RETRY_AFTER, SignedDuration::from_hours(1));
}

#[test]
fn test_a_failure_after_a_check_that_worked_retries_within_the_hour_and_a_retry_that_works_waits_a_day()
 {
    let w = world();
    w.checker.check();
    w.clock.advance(2.hours());
    w.feed
        .set(Err(SourceError::Unreachable("offline".to_owned())));
    w.checker.check();
    w.clock.advance(1.hour());
    assert!(w.checker.due(now(&w.clock)));
    w.feed.set(Ok(release("0.17.0")));
    w.checker.check();
    w.clock.advance(23.hours().minutes(59));
    assert!(
        !w.checker.due(now(&w.clock)),
        "the check that worked starts a new day"
    );
    w.clock.advance(1.minute());
    assert!(w.checker.due(now(&w.clock)));
}

#[test]
fn regression_a_failure_long_after_the_last_check_that_worked_still_waits_an_hour() {
    let w = world();
    w.checker.check();
    w.clock.advance(25.hours());
    w.feed
        .set(Err(SourceError::Unreachable("offline".to_owned())));
    w.checker.check();
    assert!(
        !w.checker.due(now(&w.clock)),
        "not asked again at every tick while offline"
    );
    w.clock.advance(59.minutes());
    assert!(!w.checker.due(now(&w.clock)));
    w.clock.advance(1.minute());
    assert!(w.checker.due(now(&w.clock)));
}

#[test]
fn test_a_check_that_works_again_clears_the_error() {
    let w = world();
    w.feed
        .set(Err(SourceError::Unreachable("offline".to_owned())));
    w.checker.check();
    w.feed.set(Ok(release("0.17.0")));
    assert!(w.checker.check().error.is_none());
}

#[test]
fn test_before_any_check_nothing_is_known() {
    let status = world().checker.status();
    assert!(status.offered.is_none() && status.latest.is_none() && status.checked_at.is_none());
    assert!(status.error.is_none() && !status.checking);
}

#[test]
fn test_a_new_version_is_logged_once_however_often_it_is_seen() {
    let w = world();
    let ((), logs) = logs_at(Level::INFO, || {
        w.checker.check();
        w.checker.check();
        w.feed.set(Ok(release("0.18.0")));
        w.checker.check();
    });
    let lines: Vec<&str> = logs
        .lines()
        .filter(|line| line.contains(" INFO "))
        .collect();
    assert_eq!(lines.len(), 2, "{logs}");
    assert!(
        lines[0].ends_with("version 0.17.0 is out (running 0.16.1)"),
        "{logs}"
    );
    assert!(
        lines[1].ends_with("version 0.18.0 is out (running 0.16.1)"),
        "{logs}"
    );
}

#[test]
fn test_being_up_to_date_logs_nothing_at_info() {
    let w = world();
    w.feed.set(Ok(release("0.16.1")));
    let (_, logs) = logs_at(Level::INFO, || w.checker.check());
    assert_eq!(logs, "");
}
