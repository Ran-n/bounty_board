/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.072814
+ Revised: 	2026/12/23 15:00:14.385695
*/

//! The scheduler (Python's `tests/application/test_services_misc.py`, scheduler part): when a check is due, what an
//! iteration does, the requested reads, the worker thread and the listeners (its lookups: `scheduler_lookups.rs`).

use super::board::seed;
use super::support::{WAIT, regionals_page, titled};
use super::world::World;
use crate::scheduler::Worker;
use bounty_board_core::clock::Clock;
use bounty_board_core::events::Regional;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::testing::{REG_URL, regional};
use bounty_board_events::Prizes;
use bounty_board_products::Product;
use bounty_board_products::testing::product;
use bounty_board_stores::testing::{home, store_event};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Set by the first listener call that finds `ready` true.
fn told_when(w: &World, ready: impl Fn() -> bool + Send + Sync + 'static) -> StopSignal {
    let told = StopSignal::new();
    let flag = told.clone();
    w.scheduler.subscribe(move || {
        if ready() {
            flag.set();
        }
    });
    told
}

pub fn told(w: &World) -> StopSignal {
    told_when(w, || true)
}

/// The listener calls, counted.
fn counted(w: &World) -> Arc<AtomicUsize> {
    let calls = Arc::new(AtomicUsize::new(0));
    let it = calls.clone();
    w.scheduler.subscribe(move || {
        it.fetch_add(1, Ordering::SeqCst);
    });
    calls
}

fn last_run_id(w: &World) -> i64 {
    w.board.last_run().unwrap().expect("a run").id
}

#[test]
fn test_check_due_rules() {
    let w = World::new();
    assert!(w.scheduler.check_due().unwrap());
    seed(&w, &[regional()]);
    assert!(!w.scheduler.check_due().unwrap());
    w.clock.advance(23.hours());
    assert!(!w.scheduler.check_due().unwrap());
    w.clock.advance(1.hour());
    assert!(w.scheduler.check_due().unwrap());
    w.site
        .pages_fail(SourceError::Unreachable("offline".to_owned()));
    w.run_check();
    w.clock.advance(10.minutes());
    assert!(!w.scheduler.check_due().unwrap());
    w.clock.advance(6.minutes());
    assert!(w.scheduler.check_due().unwrap());
}

#[test]
fn regression_a_clock_set_back_doesnt_stop_the_checks_until_it_catches_up() {
    let w = World::new();
    seed(&w, &[regional()]);
    w.clock.advance(-10.minutes());
    assert!(!w.scheduler.check_due().unwrap(), "a clock put right");
    w.clock.advance(-24.hours());
    assert!(w.scheduler.check_due().unwrap());
}

#[test]
fn test_run_once_checks_then_sends_timed_alerts() {
    let w = World::new();
    w.site.pages(&[regionals_page()]);
    w.site.regionals(REG_URL, &[regional()]);
    let events = counted(&w);
    w.scheduler.run_once().unwrap();
    assert!(w.board.last_run().unwrap().is_some() && events.load(Ordering::SeqCst) > 0);
    let now = TimeZone::UTC.to_datetime(w.clock.now());
    let later = now.with().month(11).day(20).build().unwrap();
    w.clock.set(TimeZone::UTC.to_timestamp(later).unwrap());
    w.scheduler.run_once().unwrap(); // interval has passed: checks again, and the check adds the due reminder
    assert!(w.kinds().contains(&"reminder".to_owned()));
}

#[test]
fn test_trigger_forces_a_check() {
    let w = World::new();
    seed(&w, &[regional()]);
    w.scheduler.trigger_check();
    w.scheduler.run_once().unwrap();
    assert_eq!(last_run_id(&w), 2);
}

/// The flag was set after the trigger, so a check that finished first left the spinner on for good.
#[test]
fn regression_the_header_check_sets_checking_before_it_asks_the_scheduler() {
    let w = World::new();
    seed(&w, &[regional()]);
    w.scheduler.check_now();
    assert!(w.scheduler.checking(), "shown before the worker wakes");
    w.scheduler.run_once().unwrap();
    assert!(!w.scheduler.checking());
    assert_eq!(last_run_id(&w), 2);
}

#[test]
fn test_trigger_stores_check_searches_store_events_on_their_own() {
    let w = World::new();
    seed(&w, &[regional()]);
    w.update(|s| s.home = home());
    w.store_source.returns(&[store_event(1)]);
    crate::source_update::SourceRefresh::update(w.stores.as_ref()).unwrap(); // stored quietly
    let mut new = store_event(2);
    new.listed_at = Some(w.clock.now());
    w.store_source.returns(&[store_event(1), new]);
    w.scheduler.trigger_stores_check();
    assert!(w.scheduler.checking_stores()); // shown at once, before the worker wakes
    w.scheduler.run_once().unwrap();
    assert!(w.store_source.searched().len() == 2 && !w.scheduler.checking_stores());
    assert_eq!(last_run_id(&w), 1); // no site check
    let ids: Vec<i64> = w
        .board
        .store_events(None)
        .unwrap()
        .iter()
        .map(|v| v.event.id)
        .collect();
    assert_eq!(ids, [1, 2]);
    assert!(w.kinds().contains(&"new_store_event".to_owned())); // its alert went out
}

#[test]
fn test_a_failed_store_search_on_its_own_shows_in_the_header() {
    let w = World::new();
    seed(&w, &[regional()]);
    w.update(|s| s.home = home());
    w.store_source
        .fails(SourceError::Unreachable("TCG+ down".to_owned()));
    w.scheduler.trigger_stores_check();
    w.scheduler.run_once().unwrap();
    assert_eq!(w.scheduler.last_error(), super::support::STORE_DOWN);
    assert!(!w.scheduler.checking_stores());
}

#[test]
fn test_a_full_check_serves_a_requested_store_search() {
    let w = World::new();
    w.update(|s| s.home = home());
    w.scheduler.trigger_stores_check();
    w.scheduler.trigger_check();
    w.scheduler.run_once().unwrap();
    w.scheduler.run_once().unwrap();
    assert!(w.store_source.searched().len() == 1 && !w.scheduler.checking_stores());
}

#[test]
fn test_thread_starts_and_stops_cleanly() {
    let w = World::new();
    w.site.pages(&[regionals_page()]);
    let done = told(&w);
    w.scheduler.start().unwrap();
    assert!(done.wait(WAIT));
    w.scheduler.stop(WAIT);
    assert!(!w.scheduler.checking());
}

#[test]
fn test_loop_survives_and_reports_unexpected_errors() {
    let w = World::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let reported = told(&w);
    w.scheduler
        .start_with(Arc::new(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            panic!("db locked");
        }))
        .unwrap();
    assert!(reported.wait(WAIT));
    w.scheduler.stop(WAIT);
    assert_eq!(w.scheduler.last_error(), super::support::BUG);
    assert!(calls.load(Ordering::SeqCst) >= 1);
}

#[test]
fn test_start_checks_at_once_when_regionals_have_no_prizes() {
    let w = World::new();
    seed(&w, &[regional()]);
    let mut work = w.uow.begin().unwrap();
    work.prizes().replace(REG_URL, &[]).unwrap(); // as after upgrading from a version without prizes
    work.commit().unwrap();
    assert!(w.scheduler.missing_prizes().unwrap());
    let uow = w.uow.clone();
    let stored = told_when(&w, move || {
        let prizes = uow.begin().unwrap().prizes().all().unwrap();
        prizes.get(REG_URL).is_some_and(|table| !table.is_empty())
    });
    w.scheduler.start().unwrap();
    let forced = stored.wait(WAIT); // the forced check stored them
    w.scheduler.stop(WAIT);
    assert!(forced);
}

#[test]
fn test_start_does_not_force_a_check_when_prizes_are_stored() {
    let w = World::new();
    seed(&w, &[regional()]);
    assert!(!w.scheduler.missing_prizes().unwrap());
    assert!(!w.scheduler.state().forced.check);
}

#[test]
fn test_a_page_without_a_prize_table_does_not_force_a_check_at_every_start() {
    let w = World::new();
    let fest = "https://example.test/events/treasure-fest.html";
    w.site
        .pages(&[regionals_page(), titled(fest, "Fest London")]);
    w.site.regionals(REG_URL, &[regional()]);
    let at_fest = Regional {
        organizer: "Fest".to_owned(),
        page_url: fest.to_owned(),
        ..regional()
    };
    w.site.regionals(fest, &[at_fest]);
    w.site.prizes(fest, Vec::new()); // festival pages list a venue but no prizes
    w.run_check();
    let without: BTreeSet<String> = w
        .board
        .regionals()
        .unwrap()
        .into_iter()
        .filter(|v| v.prizes.is_empty())
        .map(|v| v.regional.page_url)
        .collect();
    assert_eq!(without, BTreeSet::from([fest.to_owned()]));
    assert!(!w.scheduler.missing_prizes().unwrap());
}

#[test]
fn test_start_checks_at_once_when_the_product_list_was_never_read() {
    let w = World::new();
    seed(&w, &[regional()]); // a check from before products were read: none stored
    assert!(w.scheduler.products_never_read().unwrap());
    w.product_source.returns(&[product()]);
    let products = w.products.clone();
    let stored = told_when(&w, move || !products.listing().unwrap().is_empty());
    w.scheduler.start().unwrap();
    let forced = stored.wait(WAIT); // the forced check read the list
    w.scheduler.stop(WAIT);
    assert!(forced);
}

#[test]
fn test_no_forced_check_once_products_are_stored_or_before_any_check() {
    let w = World::new();
    assert!(!w.scheduler.products_never_read().unwrap()); // fresh install: the first check is due anyway
    w.product_source.returns(&[product()]);
    w.run_check();
    assert!(!w.scheduler.products_never_read().unwrap());
}

#[test]
fn test_products_check_reads_only_the_product_list_and_sends_its_alerts() {
    let w = World::new();
    seed(&w, &[regional()]); // also the first, quiet product read (an empty list)
    w.product_source.returns(&[product()]);
    crate::source_update::SourceRefresh::update(w.products.as_ref()).unwrap();
    w.clock.advance(5.minutes());
    let (reads, pages_before) = (w.product_source.reads(), w.board.pages().unwrap().len());
    let eb05 = Product {
        link: "https://example.test/p/eb05.html".to_owned(),
        title: "EB-05".to_owned(),
        release_date: None,
        ..product()
    };
    w.product_source.returns(&[product(), eb05]);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (log, scheduler) = (seen.clone(), Arc::downgrade(&w.scheduler));
    w.scheduler.subscribe(move || {
        if let Some(scheduler) = scheduler.upgrade() {
            log.lock().unwrap().push(scheduler.checking_products());
        }
    });
    w.scheduler.trigger_products_check();
    w.scheduler.run_once().unwrap();
    assert_eq!(w.product_source.reads(), reads + 1);
    assert_eq!(*seen.lock().unwrap(), [true, false]);
    assert!(!w.scheduler.checking());
    assert_eq!(w.notifications()[0].kind, "new_product");
    assert_eq!(w.board.pages().unwrap().len(), pages_before);
}

/// The spinner shows from the click on; a check that ends at once has the last word.
#[test]
fn test_the_products_check_sets_checking_before_it_asks_the_scheduler() {
    let w = World::new();
    seed(&w, &[regional()]);
    w.scheduler.trigger_products_check();
    assert!(w.scheduler.checking_products(), "before the worker wakes");
    w.scheduler.run_once().unwrap();
    assert!(!w.scheduler.checking_products());
}

#[test]
fn test_a_due_full_check_also_covers_a_requested_products_check() {
    let w = World::new();
    w.scheduler.trigger_products_check();
    w.scheduler.run_once().unwrap(); // nothing checked yet: the full check is due and reads products too
    assert_eq!(w.product_source.reads(), 1);
    w.scheduler.run_once().unwrap();
    assert_eq!(w.product_source.reads(), 1); // the request was served by the full check
}

#[test]
fn regression_listeners_are_called_one_at_a_time_while_lookups_finish_together() {
    // Lookups now finish side by side, each refreshing the window: listeners were called from several threads at
    // once, and a subscription could change the list while it was being walked.
    let w = World::new();
    let counts = Arc::new(Mutex::new((0_usize, 0_usize))); // inside, most
    let it = counts.clone();
    w.scheduler.subscribe(move || {
        {
            let mut c = it.lock().unwrap();
            c.0 += 1;
            c.1 = c.1.max(c.0);
        }
        std::thread::sleep(Duration::from_millis(20));
        it.lock().unwrap().0 -= 1;
    });
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| w.scheduler.notify());
        }
    });
    assert_eq!(counts.lock().unwrap().1, 1);
}

#[test]
fn test_timed_alerts_due_between_checks_are_sent_without_a_check() {
    let w = World::new();
    let opening = Regional {
        date_text: "November 28-29, 2026".to_owned(),
        registration_note: "Registration begins 5th October 9AM(CEST)".to_owned(),
        ..regional()
    };
    seed(&w, &[opening]);
    // the check ran at the seed's time: not due again
    w.clock
        .set("2026-10-05T06:40:00Z".parse::<Timestamp>().unwrap());
    let seen = counted(&w);
    assert!(!w.scheduler.check_due().unwrap());
    w.scheduler.run_once().unwrap();
    assert!(w.kinds().contains(&"registration_opening".to_owned()));
    assert_eq!(seen.load(Ordering::SeqCst), 1);
}

#[test]
fn test_a_products_check_with_nothing_new_sends_nothing() {
    let w = World::new();
    seed(&w, &[regional()]);
    w.clock.advance(5.minutes());
    let sent = w.notifications().len();
    w.scheduler.trigger_products_check();
    w.scheduler.run_once().unwrap();
    assert!(w.notifications().len() == sent && !w.scheduler.checking_products());
}

#[test]
fn test_a_thread_that_will_not_stop_is_logged() {
    let w = World::new();
    let release = StopSignal::new();
    let held = release.clone();
    let hung = Worker::spawn("hung-worker", move || {
        held.wait(WAIT);
    })
    .unwrap();
    w.scheduler.adopt_worker(hung);
    let ((), log) = logs(|| w.scheduler.stop(Duration::from_millis(50)));
    release.set();
    assert!(log.contains("thread hung-worker did not stop"), "{log}");
}

#[test]
fn test_a_listener_that_fails_does_not_stop_the_others() {
    let w = World::new();
    w.scheduler.subscribe(|| panic!("window gone"));
    let heard = counted(&w);
    let ((), log) = logs(|| w.scheduler.notify());
    assert_eq!(heard.load(Ordering::SeqCst), 1);
    assert!(log.contains("scheduler listener failed"), "{log}");
}
