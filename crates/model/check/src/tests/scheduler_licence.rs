/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.153255
+ Revised: 	2026/12/19 23:21:46.109803
*/

//! The scheduler while the app isn't licensed (Python's `tests/application/test_scheduler_licence.py`): no
//! check, no alert, no lookup, and everything that waited runs once it is.

use super::support::{WAIT, regionals_page};
use super::world::World;
use crate::scheduler::{LookupFn, Lookups, Scheduler, SchedulerParts, TICK, always};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A world whose app may not work yet.
fn locked() -> World {
    let w = World::new();
    w.allowed.store(false, Ordering::SeqCst);
    w
}

fn unlock(w: &World) {
    w.allowed.store(true, Ordering::SeqCst);
}

#[test]
fn regression_while_locked_nothing_is_checked_even_when_asked() {
    let w = locked();
    w.site.pages(&[regionals_page()]);
    w.scheduler.trigger_check();
    w.scheduler.run_once().unwrap();
    assert!(w.board.last_run().unwrap().is_none());
}

#[test]
fn regression_while_locked_no_timed_alert_goes_out() {
    let w = World::new();
    w.site.pages(&[regionals_page()]);
    w.run_check(); // the check isn't due: only the timed alerts would be
    w.allowed.store(false, Ordering::SeqCst);
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    w.timed_switch.replace(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(Vec::new())
    });
    assert!(!w.scheduler.check_due().unwrap());
    w.scheduler.run_once().unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    unlock(&w);
    w.scheduler.run_once().unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn regression_while_locked_no_lookup_starts() {
    let w = locked();
    w.scheduler.start_lookups();
    assert_eq!(w.scheduler.lookup_threads(), 0);
}

#[test]
fn regression_a_requested_check_waits_for_the_licence_then_runs() {
    let w = locked();
    w.site.pages(&[regionals_page()]);
    w.scheduler.trigger_check();
    w.scheduler.run_once().unwrap();
    unlock(&w);
    w.scheduler.resume();
    assert!(w.scheduler.woken());
    assert!(w.scheduler.wait_for_lookups(WAIT));
    assert_eq!(
        w.scheduler.lookup_threads(),
        1,
        "the lookups left over start"
    );
    w.scheduler.run_once().unwrap();
    assert!(w.board.last_run().unwrap().is_some());
}

#[test]
fn regression_by_default_the_scheduler_may_always_work() {
    // Rust has no default: `always()` is what a caller with no licence to ask passes
    let w = World::new();
    w.site.pages(&[regionals_page()]);
    let nothing: LookupFn = Arc::new(|_| Ok(0));
    let parts = SchedulerParts {
        check: w.check.clone(),
        timed: w.timed.clone(),
        outlet: w.dispatcher.clone(),
        products: w.products.clone(),
        stores: w.stores.clone(),
        lookups: Lookups {
            first: Vec::new(),
            geocoding: nothing.clone(),
            prices: nothing.clone(),
            pictures: nothing,
            also: Vec::new(),
        },
        settings: w.settings.clone(),
        clock: Arc::new(w.clock.clone()),
        allowed: always(),
        updates: None,
        tick: TICK,
    };
    let scheduler = Arc::new(Scheduler::new(w.uow.clone(), parts));
    scheduler.run_once().unwrap();
    assert!(w.board.last_run().unwrap().is_some(), "it checks");
    assert!(scheduler.wait_for_lookups(WAIT));
    assert_eq!(scheduler.lookup_threads(), 1, "and looks things up");
}
