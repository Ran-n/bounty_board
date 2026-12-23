/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 03:01:26.378837
+ Revised: 	2026/12/16 04:26:14.468112
*/

//! The automatic entries' timer thread and stops: a stop before it started, a pass that fails on the thread, a
//! timer busy past the stop's timeout, a stop between players at the opening, and a clash named with the
//! credential store gone.

use super::auto_world::{EVENT, World, opens, shift};
use crate::{EntryError, EntryOutcome, EntryResult};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::store::StoreError;
use jiff::SignedDuration;
use std::sync::Arc;
use std::time::Duration;
use tracing::Level;

#[test]
fn unit_a_stop_before_the_thread_started_only_logs() {
    let world = World::new();
    let (_, logged) = logs_at(Level::INFO, || world.auto.stop(Duration::from_secs(1)));
    assert!(logged.contains("auto entries stopped"), "{logged}");
    // stopping: the pass leaves the arms be
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    world.at(opens());
    world.auto.tick().unwrap();
    assert!(world.posts().is_empty());
}

#[test]
fn unit_a_failing_pass_on_the_thread_is_logged_and_the_timer_goes_on() {
    let world = World::with_max_sleep(Some(SignedDuration::from_millis(10)));
    world
        .wired
        .uow
        .fail_with(Some(StoreError::Failed("disk full".to_owned())));
    let (_, logged) = logs_at(Level::ERROR, || {
        world.auto.start().unwrap();
        while world.wired.uow.begun() < 3 {
            std::thread::yield_now();
        }
        world.auto.stop(Duration::from_secs(5));
    });
    assert!(
        logged.contains("an automatic entry pass failed: the database failed"),
        "{logged}"
    );
}

#[test]
fn unit_a_timer_busy_past_the_stop_timeout_is_logged() {
    let world = World::new();
    let (began, begun) = std::sync::mpsc::channel();
    world.auto.follow_rules(Box::new(move || {
        // the receiver goes once the test heard it once
        let _told = began.send(());
        std::thread::sleep(Duration::from_millis(300));
        Ok(0)
    }));
    let (_, logged) = logs_at(Level::ERROR, || {
        world.auto.start().unwrap();
        begun.recv().unwrap();
        world.auto.stop(Duration::from_millis(10));
    });
    assert!(logged.contains("did not stop within"), "{logged}");
    // the thread ends at its next look at the stop
    std::thread::sleep(Duration::from_millis(500));
}

#[test]
fn unit_a_stop_between_players_at_the_opening_leaves_the_next_armed() {
    let world = World::new();
    world.armed_both();
    world.at(shift(opens(), -crate::auto_entries::WARM_UP));
    world.auto.tick().unwrap();
    let auto = Arc::clone(&world.auto);
    *world.wired.api.register_hook.lock().unwrap() = Some(Arc::new(move |api, token, event| {
        auto.stop(Duration::ZERO);
        api.answer_register(token, event)
    }));
    world.at(opens());
    world.auto.tick().unwrap();
    // the hook held the timer: let it go
    *world.wired.api.register_hook.lock().unwrap() = None;
    assert_eq!(world.posts(), ["Ran"]);
}

#[test]
fn unit_a_credential_store_failing_while_a_clash_is_named_is_raised() {
    let world = World::new();
    world.wired.api.with(|s| {
        s.conditions_for
            .insert(EVENT, crate::EntryConditions::default())
    });
    let vault = Arc::clone(&world.wired.vault);
    *world.wired.api.register_hook.lock().unwrap() = Some(Arc::new(move |_, _, _| {
        vault.hook(Some(Arc::new(|_, _| {
            Some(Err(bounty_board_core::failures::SecretVaultError(
                "locked".to_owned(),
            )))
        })));
        Ok(EntryResult::new(EntryOutcome::TimeClash))
    }));
    let entered = world.wired.entries.enter(world.wired.ran, EVENT);
    assert!(matches!(entered, Err(EntryError::Vault(_))), "{entered:?}");
}

/// A panic outside the pass's own guard (here the clock's) ends the thread: the stop names it instead of hanging.
#[test]
fn unit_a_timer_thread_that_panicked_is_named_at_the_stop() {
    let world = World::new();
    let broken = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (clock, panics) = (world.wired.clock.clone(), Arc::clone(&broken));
    let (broke, heard) = std::sync::mpsc::channel();
    let parts = crate::AutoEntryParts {
        clock: Arc::new(move || {
            if panics.load(std::sync::atomic::Ordering::SeqCst) {
                // the test waits for this before it stops the thread
                let _told = broke.send(());
                panic!("the clock broke");
            }
            bounty_board_core::clock::Clock::now(&clock)
        }),
        ..World::parts(&world.wired, &world.sink)
    };
    let auto = Arc::new(
        crate::AutoEntries::with(world.wired.uow.clone(), parts, Arc::new(|| true), None)
            .expect("the arms read"),
    );
    broken.store(true, std::sync::atomic::Ordering::SeqCst);
    let (_, logged) = logs_at(Level::ERROR, || {
        auto.start().unwrap();
        heard.recv_timeout(Duration::from_secs(5)).unwrap();
        auto.stop(Duration::from_secs(5));
    });
    assert!(logged.contains("ended with a panic"), "{logged}");
}

#[test]
fn unit_only_the_failures_tcg_plus_and_the_vault_give_are_expected() {
    let source = EntryError::Source(bounty_board_core::failures::SourceError::Unreachable(
        "down".to_owned(),
    ));
    let vault = EntryError::Vault(bounty_board_core::failures::SecretVaultError(
        "locked".to_owned(),
    ));
    let bug = EntryError::Store(StoreError::Failed("disk full".to_owned()));
    assert!(matches!(source.expected(), Ok(EntryError::Source(_))));
    assert!(matches!(vault.expected(), Ok(EntryError::Vault(_))));
    assert!(matches!(bug.expected(), Err(EntryError::Store(_))));
}

/// Python catches any exception from one player's entry, puts it in the alert and fires the next player; a panic
/// for the first player unwound out of the whole pass, so the second was never sent at the opening.
#[test]
fn regression_a_bug_for_one_player_still_lets_the_next_fire() {
    let world = World::new();
    world.armed_both();
    let first = Arc::new(std::sync::atomic::AtomicBool::new(true));
    *world.wired.api.register_hook.lock().unwrap() = Some(Arc::new(move |api, token, event| {
        if first.swap(false, std::sync::atomic::Ordering::SeqCst) {
            panic!("the fake broke");
        }
        api.answer_register(token, event)
    }));
    world.at(opens());
    let (found, logged) = logs_at(Level::ERROR, || world.auto.tick());
    assert!(found.is_ok(), "{found:?}");
    assert!(
        logged.contains("automatic entry of player") && logged.contains("the fake broke"),
        "{logged}"
    );
    assert_eq!(world.posts(), ["Ana"]);
    let bug =
        crate::entry_text::problem_text(&EntryError::Panicked("the fake broke".to_owned()), "Alba");
    let (_, body) = super::app_timer::one_record(&world);
    assert!(
        body.contains(&bug) && body.contains("Lago: entered."),
        "{body}"
    );
    assert!(world.auto.armed(EVENT).is_empty());
}

#[test]
fn unit_a_panic_without_a_text_message_is_named() {
    let world = World::new();
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    *world.wired.api.register_hook.lock().unwrap() = Some(Arc::new(|_, _, _| {
        std::panic::panic_any(7_u8);
    }));
    world.at(opens());
    let (_, logged) = logs_at(Level::ERROR, || world.auto.tick().unwrap());
    assert!(
        logged.contains(r#"failed: Panicked("a panic")"#),
        "{logged}"
    );
}
