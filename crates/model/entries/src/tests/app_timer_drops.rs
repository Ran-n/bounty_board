/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.981480
+ Revised: 	2026/12/16 03:56:13.321736
*/

//! Arms the timer drops or holds: a questionnaire or a sign-out at the warm-up, an opening missed, a cancelled event,
//! the app unlicensed, an entry TCG+ already lists.

use super::app_timer::{one_record, warm_up};
use super::auto_world::{EVENT, World, asks, listed, not_open, opens, shift};
use crate::EntryConditions;
use bounty_board_stores::StoreEvent;
use jiff::SignedDuration;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

#[test]
fn test_a_questionnaire_appearing_before_the_opening_drops_the_arm() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let asking = EntryConditions {
        questionnaire: asks(),
        ..EntryConditions::opening(opens())
    };
    world
        .wired
        .api
        .with(|s| s.conditions_for.insert(EVENT, asking));
    warm_up(&world);
    assert!(world.auto.armed(EVENT).is_empty());
    assert!(one_record(&world).1.contains("by hand"));
    world.at(opens());
    world.auto.tick().unwrap();
    assert!(world.posts().is_empty());
}

#[test]
fn test_signed_out_at_the_warm_up_drops_the_arm() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.wired.entries.sign_out(world.wired.ran).unwrap();
    warm_up(&world);
    let body = one_record(&world).1;
    assert!(
        body.contains("Alba: not entered, they aren't signed in to TCG+."),
        "{body}"
    );
}

#[test]
fn test_a_missed_opening_fires_once_late() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.wired.api.with(|s| s.answer = not_open());
    // the app was closed at the opening
    world.at(shift(opens(), SignedDuration::from_hours(3)));
    world.auto.tick().unwrap();
    assert_eq!(world.posts(), ["Ran"]);
    assert!(world.slept().is_empty());
    assert!(
        one_record(&world)
            .1
            .contains("Late: the app wasn't running")
    );
}

#[test]
fn test_an_opening_missed_by_over_a_day_is_dropped() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.at(shift(opens(), SignedDuration::from_hours(25)));
    world.auto.tick().unwrap();
    assert!(world.posts().is_empty() && world.auto.armed(EVENT).is_empty());
    assert!(one_record(&world).1.contains("over a day ago"));
}

#[test]
fn test_a_cancelled_event_drops_the_arm() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.wired.list(&[StoreEvent {
        cancelled: true,
        ..listed()
    }]);
    world.auto.tick().unwrap();
    assert!(
        one_record(&world)
            .1
            .contains("the store cancelled the event")
    );
    assert!(world.posts().is_empty());
}

#[test]
fn test_while_unlicensed_nothing_fires_and_the_arm_waits() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.allowed.store(false, Ordering::SeqCst);
    world.at(opens());
    world.auto.tick().unwrap();
    assert!(world.posts().is_empty());
    assert_eq!(world.auto.armed(EVENT), BTreeSet::from([world.wired.ran]));
    world.allowed.store(true, Ordering::SeqCst);
    world.auto.tick().unwrap();
    assert_eq!(world.posts(), ["Ran"]);
    assert!(one_record(&world).1.contains("Late"));
}

#[test]
fn test_an_entry_tcg_plus_already_lists_is_disarmed_without_a_call() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world
        .wired
        .api
        .with(|s| s.entries = BTreeMap::from([("bnid-1".to_owned(), BTreeSet::from([EVENT]))]));
    world.wired.entries.refresh(None);
    world.at(opens());
    world.auto.tick().unwrap();
    assert!(
        world.posts().is_empty()
            && world.auto.armed(EVENT).is_empty()
            && world.records().is_empty()
    );
}
