/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.726364
+ Revised: 	2026/12/16 03:56:13.074447
*/

//! Arming a player for a store event, and the automatic entries' thread.

use super::auto_world::{EVENT, World, asks, opens, shift};
use crate::ports::Arming;
use crate::{AutoEntries, Entering, EntryConditions, EntryOutcome, EntryResult, THREAD};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_core::testing::start;
use jiff::{SignedDuration, ToSpan};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

fn refused(outcome: EntryOutcome) -> Option<Entering> {
    Some(Entering::Done(EntryResult::new(outcome)))
}

#[test]
fn test_arming_is_kept_in_the_database_and_shown_at_once() {
    let world = World::new();
    let ran = world.wired.ran;
    assert_eq!(world.auto.arm(ran, EVENT).unwrap(), None);
    assert_eq!(world.auto.armed(EVENT), BTreeSet::from([ran]));
    // the app restarted
    let again = AutoEntries::new(
        world.wired.uow.clone(),
        World::parts(&world.wired, &world.sink),
    )
    .unwrap();
    assert_eq!(again.armed(EVENT), BTreeSet::from([ran]));
    world.auto.disarm(ran, EVENT).unwrap();
    assert!(world.auto.armed(EVENT).is_empty());
    let later = AutoEntries::new(
        world.wired.uow.clone(),
        World::parts(&world.wired, &world.sink),
    )
    .unwrap();
    assert!(later.armed(EVENT).is_empty());
}

#[test]
fn test_arming_reads_the_conditions_but_sends_nothing() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let reads = world.wired.api.with(|s| s.reads.clone());
    assert_eq!(reads, [("conditions".to_owned(), "Ran".to_owned(), EVENT)]);
    assert!(world.posts().is_empty());
}

#[test]
fn test_an_event_asking_questions_is_not_armed() {
    let world = World::new();
    let conditions = EntryConditions {
        questionnaire: asks(),
        ..EntryConditions::opening(opens())
    };
    world
        .wired
        .api
        .with(|s| s.conditions_for.insert(EVENT, conditions));
    assert_eq!(
        world.auto.arm(world.wired.ran, EVENT).unwrap(),
        refused(EntryOutcome::ArmNeedsAnswers)
    );
    assert!(world.auto.armed(EVENT).is_empty());
}

#[test]
fn test_an_event_the_app_could_not_enter_is_refused_when_arming() {
    let opening = || EntryConditions::opening(opens());
    let cases = [
        (
            EntryConditions {
                at_store: true,
                ..opening()
            },
            EntryOutcome::AtStore,
        ),
        (
            EntryConditions {
                event_cancelled: true,
                ..opening()
            },
            EntryOutcome::EventCancelled,
        ),
        (
            EntryConditions {
                team: true,
                ..opening()
            },
            EntryOutcome::NeedsSite,
        ),
    ];
    for (conditions, outcome) in cases {
        let world = World::new();
        world
            .wired
            .api
            .with(|s| s.conditions_for.insert(EVENT, conditions));
        assert_eq!(
            world.auto.arm(world.wired.ran, EVENT).unwrap(),
            refused(outcome)
        );
        assert!(world.auto.armed(EVENT).is_empty());
    }
}

#[test]
fn test_arming_once_registration_opened_enters_at_once() {
    let world = World::new();
    let opened = EntryConditions::opening(shift(start(), SignedDuration::from_mins(-1)));
    world
        .wired
        .api
        .with(|s| s.conditions_for.insert(EVENT, opened));
    assert_eq!(
        world.auto.arm(world.wired.ran, EVENT).unwrap(),
        refused(EntryOutcome::Registered)
    );
    assert_eq!(world.posts(), ["Ran"]);
    assert!(world.auto.armed(EVENT).is_empty());
}

#[test]
fn test_arming_twice_keeps_the_first_place_in_the_order() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let first = world.now();
    world.wired.clock.advance(30.seconds());
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let armed = world
        .wired
        .uow
        .begin()
        .unwrap()
        .auto_entries()
        .armed()
        .unwrap();
    assert_eq!(armed.len(), 1);
    assert_eq!(armed[0].armed_at, first);
}

#[test]
fn test_the_thread_starts_and_stops_within_the_timeout() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world
        .wired
        .clock
        .set(shift(opens(), SignedDuration::from_secs(1)));
    let named = Arc::new(std::sync::Mutex::new(None));
    let seen = Arc::clone(&named);
    world.auto.subscribe(Box::new(move || {
        *seen.lock().unwrap() = std::thread::current().name().map(str::to_owned);
    }));
    world.auto.start().unwrap();
    for _ in 0..500 {
        if named.lock().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let (_, logged) = logs_at(tracing::Level::INFO, || {
        world.auto.stop(Duration::from_secs(5))
    });
    assert_eq!(named.lock().unwrap().as_deref(), Some(THREAD));
    assert!(
        logged.contains("auto entries stopped") && !logged.contains("did not stop"),
        "{logged}"
    );
}

#[test]
fn test_a_bug_in_one_pass_does_not_end_the_thread() {
    let world = World::with_max_sleep(Some(SignedDuration::from_millis(10)));
    let passes = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&passes);
    world.wired.uow.on_begin(Some(Arc::new(move || {
        if counted.fetch_add(1, Ordering::SeqCst) == 0 {
            panic!("boom");
        }
    })));
    let (_, logged) = logs_at(tracing::Level::ERROR, || {
        world.auto.start().unwrap();
        for _ in 0..200 {
            if passes.load(Ordering::SeqCst) >= 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        world.auto.stop(Duration::from_secs(5));
    });
    world.wired.uow.on_begin(None);
    assert!(passes.load(Ordering::SeqCst) >= 2);
    assert!(
        logged.contains("an automatic entry pass failed"),
        "{logged}"
    );
}
