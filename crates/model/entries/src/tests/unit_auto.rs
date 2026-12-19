/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.157963
+ Revised: 	2026/12/16 04:26:14.418278
*/

//! The automatic entries' failure paths the use case tests pass by: a listener's bug, a database that fails
//! mid-pass, a stop between tries, an event gone or removed, a waiting-list place and a warm-up TCG+ turns down.

use super::auto_world::{EVENT, World, opens, shift};
use crate::{AutoEntries, EntryError, EntryOutcome, EntryResult};
use bounty_board_core::diff::Diff;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::store::StoreError;
use bounty_board_stores::ports::StoreEventStore;
use std::sync::{Arc, Mutex};
use tracing::Level;

#[test]
fn unit_arms_unreadable_after_the_rules_and_a_listener_bug_are_logged() {
    let world = World::new();
    let uow = world.wired.uow.clone();
    world.auto.follow_rules(Box::new(move || {
        uow.fail_with(Some(StoreError::Failed("disk full".to_owned())));
        Ok(1)
    }));
    let heard: Arc<Mutex<usize>> = Arc::default();
    let hearing = Arc::clone(&heard);
    world
        .auto
        .subscribe(Box::new(|| panic!("a bug in a listener")));
    world
        .auto
        .subscribe(Box::new(move || *hearing.lock().unwrap() += 1));
    world.auto.rules_due();
    let (_, logged) = logs_at(Level::ERROR, || world.auto.apply_rules());
    assert!(logged.contains("reading the arms failed"), "{logged}");
    assert!(
        logged.contains("an automatic entry listener failed: a bug in a listener"),
        "{logged}"
    );
    // the next listener still heard
    assert_eq!(*heard.lock().unwrap(), 1);
}

#[test]
fn unit_an_event_gone_from_the_database_drops_its_arms() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world
        .wired
        .uow
        .update(|state| state.store_events = Default::default());
    world.auto.tick().unwrap();
    assert!(world.auto.armed(EVENT).is_empty());
}

#[test]
fn unit_an_event_removed_from_the_site_drops_its_arms_with_an_alert() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let now = world.now();
    let removed = Diff {
        removed: vec![EVENT],
        ..Diff::default()
    };
    world
        .wired
        .uow
        .update(|state| state.store_events.apply_diff(&removed, now))
        .unwrap();
    world.auto.tick().unwrap();
    assert!(world.auto.armed(EVENT).is_empty());
    assert_eq!(world.records().len(), 1);
}

#[test]
fn unit_a_waiting_list_place_reads_as_such_in_the_alert() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world
        .wired
        .api
        .with(|s| s.answer = EntryResult::new(EntryOutcome::Waitlisted));
    world.at(opens());
    world.auto.tick().unwrap();
    let detail = world.records()[0].body.clone();
    assert!(
        detail.contains("Alba") && detail.contains("waiting list"),
        "{detail}"
    );
}

#[test]
fn unit_a_stop_between_tries_ends_the_firing() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let parts = World::parts(&world.wired, &world.sink);
    let stopped: crate::timer::Sleep = Arc::new(|_| true);
    let auto = AutoEntries::with(
        world.wired.uow.clone(),
        parts,
        Arc::new(|| true),
        Some(stopped),
    )
    .unwrap();
    world
        .wired
        .api
        .with(|s| s.answer = EntryResult::new(EntryOutcome::NotOpen));
    world.at(shift(opens(), -crate::auto_entries::WARM_UP));
    auto.tick().unwrap();
    world.at(opens());
    auto.tick().unwrap();
    // one try, then the stop: the arm stays for the next run
    assert_eq!(world.posts(), ["Ran"]);
    assert_eq!(auto.armed(EVENT).len(), 1);
}

#[test]
fn unit_a_warm_up_tcg_plus_turns_down_is_logged_and_the_entry_still_fires() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world
        .wired
        .api
        .with(|s| s.down = Some(SourceError::Unreachable("offline".to_owned())));
    world.at(shift(opens(), -crate::auto_entries::WARM_UP));
    let (_, logged) = logs_at(Level::WARN, || world.auto.tick().unwrap());
    assert!(logged.contains("warming up player"), "{logged}");
    assert_eq!(world.auto.armed(EVENT).len(), 1);
}

#[test]
fn unit_a_bug_naming_a_clash_at_the_opening_is_reported_and_disarms() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let uow = world.wired.uow.clone();
    *world.wired.api.register_hook.lock().unwrap() = Some(Arc::new(move |_, _, _| {
        uow.fail_with(Some(StoreError::Failed("disk full".to_owned())));
        Ok(EntryResult::new(EntryOutcome::TimeClash))
    }));
    world.at(opens());
    let (found, logged) = logs_at(Level::ERROR, || world.auto.tick());
    assert!(logged.contains("automatic entry of player"), "{logged}");
    // the pass itself then fails on the database
    assert!(matches!(found, Err(EntryError::Store(_))), "{found:?}");
}
