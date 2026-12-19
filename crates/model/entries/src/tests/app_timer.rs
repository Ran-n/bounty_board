/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.955470
+ Revised: 	2026/12/16 04:26:14.443343
*/

//! The automatic entries' timer: the warm-up, firing at the opening by TCG+'s clock, the retries, and the alert.

use super::auto_world::{EVENT, World, not_open, opens, shift};
use crate::auto_entries::{FIRE_TRIES, MAX_SLEEP, WARM_UP};
use crate::ports::ServerClock;
use crate::{EntryConditions, EntryOutcome, EntryResult};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use jiff::SignedDuration;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

fn secs(seconds: i64) -> SignedDuration {
    SignedDuration::from_secs(seconds)
}

pub(super) fn warm_up(world: &World) {
    world.at(shift(opens(), -WARM_UP));
    world.auto.tick().unwrap();
}

fn reads(world: &World) -> Vec<(String, String, i64)> {
    world.wired.api.with(|s| s.reads.clone())
}

/// The one alert sent: its headline and detail.
pub(super) fn one_record(world: &World) -> (String, String) {
    let records = world.records();
    assert_eq!(records.len(), 1, "{records:?}");
    (records[0].title.clone(), records[0].body.clone())
}

#[test]
fn test_nothing_happens_before_the_warm_up() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.wired.api.with(|s| s.reads.clear());
    // it looks at the clock again at least every 30 s
    assert_eq!(world.auto.tick().unwrap(), shift(world.now(), MAX_SLEEP));
    world.at(shift(opens(), -WARM_UP - secs(10)));
    assert_eq!(world.auto.tick().unwrap(), shift(opens(), -WARM_UP));
    assert!(reads(&world).is_empty() && world.posts().is_empty());
}

#[test]
fn test_the_warm_up_reads_every_armed_player_and_times_the_entry_by_tcg_plus_clock() {
    let world = World::new();
    world.armed_both();
    world.wired.api.with(|s| s.reads.clear());
    world.at(shift(opens(), -WARM_UP));
    let received = world.now();
    // TCG+ runs 2 s ahead
    let clock = ServerClock {
        server: shift(received, secs(2)),
        received,
    };
    world.wired.api.with(|s| s.clock = Some(clock));
    world.auto.tick().unwrap();
    let conditions = |name: &str| ("conditions".to_owned(), name.to_owned(), EVENT);
    assert_eq!(reads(&world), [conditions("Ran"), conditions("Ana")]);
    // 2 s by the header, plus half its whole second
    let fire = shift(opens(), -SignedDuration::from_millis(2500));
    world.at(shift(fire, -secs(5)));
    assert_eq!(world.auto.tick().unwrap(), fire);
    assert!(world.posts().is_empty());
    world.at(fire);
    world.auto.tick().unwrap();
    // in the order armed, one after the other
    assert_eq!(world.posts(), ["Ran", "Ana"]);
}

#[test]
fn test_without_a_clock_from_tcg_plus_it_fires_by_the_pc_clock() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let (_, logged) = logs_at(tracing::Level::DEBUG, || warm_up(&world));
    world.at(shift(opens(), -secs(5)));
    assert_eq!(world.auto.tick().unwrap(), opens());
    assert!(logged.contains("TCG+ gave no clock"), "{logged}");
}

#[test]
fn test_entered_at_the_opening_sends_one_alert_and_marks_them() {
    let world = World::new();
    world.armed_both();
    warm_up(&world);
    world.at(opens());
    world.auto.tick().unwrap();
    assert_eq!(world.posts(), ["Ran", "Ana"]);
    assert_eq!(
        world.wired.entries.entered(world.wired.ran, EVENT),
        Some(true)
    );
    assert!(world.auto.armed(EVENT).is_empty());
    let (title, body) = one_record(&world);
    assert!(title.contains("AUTO-ENTRY"), "{title}");
    assert!(
        body.contains("Alba: entered.") && body.contains("Lago: entered."),
        "{body}"
    );
    assert!(!body.contains("Late"), "{body}");
    world.auto.tick().unwrap();
    // nothing armed any more
    assert_eq!(world.posts(), ["Ran", "Ana"]);
    assert_eq!(world.records().len(), 1);
}

#[test]
fn test_the_firing_sends_no_other_tcg_plus_call() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    warm_up(&world);
    world.wired.api.with(|s| s.reads.clear());
    world.at(opens());
    world.auto.tick().unwrap();
    assert!(reads(&world).is_empty());
    assert_eq!(world.posts(), ["Ran"]);
}

#[test]
fn test_too_early_is_tried_again_a_second_later() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    warm_up(&world);
    world
        .wired
        .api
        .with(|s| s.answers = [not_open(), not_open()].into());
    world.at(opens());
    world.auto.tick().unwrap();
    assert_eq!(world.posts(), ["Ran"; 3]);
    assert_eq!(world.slept(), [Duration::from_secs(1); 2]);
    assert!(one_record(&world).1.contains("Alba: entered."));
}

#[test]
fn test_closed_just_after_the_opening_counts_as_too_early() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    warm_up(&world);
    world
        .wired
        .api
        .with(|s| s.answers = [EntryResult::new(EntryOutcome::Closed)].into());
    world.at(opens());
    world.auto.tick().unwrap();
    assert_eq!(world.posts(), ["Ran"; 2]);
}

#[test]
fn test_never_more_than_five_entry_calls_per_player() {
    let world = World::new();
    world.armed_both();
    warm_up(&world);
    world.wired.api.with(|s| s.answer = not_open());
    world.at(opens());
    world.auto.tick().unwrap();
    let posts = world.posts();
    let tries = usize::try_from(FIRE_TRIES).unwrap();
    assert_eq!(posts.iter().filter(|p| *p == "Ran").count(), tries);
    assert_eq!(posts.iter().filter(|p| *p == "Ana").count(), tries);
    // each round goes through the players in order
    assert_eq!(posts[..2], ["Ran", "Ana"]);
    assert!(one_record(&world).1.contains("hasn't opened yet"));
    assert!(world.auto.armed(EVENT).is_empty());
}

#[test]
fn test_one_player_failing_does_not_stop_the_next() {
    let world = World::new();
    world.armed_both();
    warm_up(&world);
    // Ran's session ends between the warm-up and the opening
    world.wired.api.with(|s| s.valid.remove("token-1"));
    world.at(opens());
    world.auto.tick().unwrap();
    assert_eq!(world.posts(), ["Ana"]);
    let body = one_record(&world).1;
    assert!(
        body.contains("signed Alba out") && body.contains("Lago: entered."),
        "{body}"
    );
}

#[test]
fn test_tcg_plus_down_at_the_opening_is_reported() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    warm_up(&world);
    world
        .wired
        .api
        .with(|s| s.down = Some(SourceError::Unreachable("unreachable".to_owned())));
    world.at(opens());
    world.auto.tick().unwrap();
    let body = one_record(&world).1;
    let last = body.lines().last().unwrap_or_default();
    assert!(!last.contains("Alba") && last.contains("TCG+"), "{body}");
    assert!(world.posts().is_empty() && world.auto.armed(EVENT).is_empty());
}

#[test]
fn test_an_opening_moved_by_tcg_plus_moves_the_firing() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let later = shift(opens(), SignedDuration::from_mins(10));
    world.wired.api.with(|s| {
        s.conditions_for
            .insert(EVENT, EntryConditions::opening(later))
    });
    warm_up(&world);
    world.at(opens());
    world.auto.tick().unwrap();
    assert!(world.posts().is_empty());
    world.at(shift(later, -secs(5)));
    assert_eq!(world.auto.tick().unwrap(), later);
    world.at(later);
    world.auto.tick().unwrap();
    assert_eq!(world.posts(), ["Ran"]);
}

#[test]
fn test_listeners_hear_when_arms_fire() {
    let world = World::new();
    let heard = Arc::new(std::sync::Mutex::new(Vec::new()));
    let hearing = Arc::clone(&heard);
    world
        .auto
        .subscribe(Box::new(move || hearing.lock().unwrap().push(true)));
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.auto.tick().unwrap();
    assert!(heard.lock().unwrap().is_empty());
    world.at(opens());
    world.auto.tick().unwrap();
    assert_eq!(*heard.lock().unwrap(), [true]);
}

#[test]
fn test_a_failing_alert_still_removes_the_arm() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.sink.fail.store(true, Ordering::SeqCst);
    world.at(opens());
    let (_, logged) = logs_at(tracing::Level::DEBUG, || world.auto.tick().unwrap());
    assert!(world.auto.armed(EVENT).is_empty());
    assert!(
        logged.contains("sending the automatic entry alert"),
        "{logged}"
    );
}

/// Python caught any exception of the dispatcher; a panicking sink must not unwind out of the pass either.
#[test]
fn regression_a_crashing_alert_sink_still_removes_the_arm_and_is_logged() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.sink.crash.store(true, Ordering::SeqCst);
    world.at(opens());
    let (_, logged) = logs_at(tracing::Level::ERROR, || world.auto.tick().unwrap());
    assert!(world.auto.armed(EVENT).is_empty());
    assert!(
        logged.contains(&format!(
            "sending the automatic entry alert for TCG+ event {EVENT} failed: attempt to divide by zero"
        )),
        "{logged}"
    );
}
