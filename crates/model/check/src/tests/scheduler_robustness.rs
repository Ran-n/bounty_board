/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.326571
+ Revised: 	2026/12/21 14:16:46.601670
*/

//! The scheduler under failure (Python's `tests/application/test_scheduler_robustness.py`): back-off after a
//! crashed check, the header's error staying until fixed, one lookup thread at a time, and the new-version check
//! after the event check, its failures kept out of the header.

use super::scheduler_lookups::Hung;
use super::support::{BUG, Barrier, STORE_DOWN, WAIT, regionals_page, said};
use super::world::World;
use crate::problem;
use crate::scheduler::{Trouble, VersionCheck, Worker, side_by_side};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::StoreError;
use bounty_board_settings::SettingsRepository;
use bounty_board_stores::testing::home;
use bounty_board_update::UpdateChecker;
use bounty_board_update::testing::{FakeReleaseFeed, release};
use jiff::{Timestamp, ToSpan};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A finished check, so that only the requested store search is due.
fn checked_once(w: &World) {
    w.site.pages(&[regionals_page()]);
    w.run_check();
}

fn tcg_plus_down(w: &World) {
    w.store_source
        .fails(SourceError::Unreachable("TCG+ down".to_owned()));
}

fn crash_checks(w: &World) -> Arc<AtomicUsize> {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    w.check_switch.replace(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        panic!("db locked");
    });
    calls
}

#[test]
fn regression_a_check_that_crashes_backs_off_instead_of_retrying_every_tick() {
    // A crashed check left its run unclosed, which the run log doesn't return, so the 15-minute back-off never
    // applied and a full check ran at every 60-second tick.
    let w = World::new();
    let calls = crash_checks(&w);
    let (ran, log) = logs(|| w.scheduler.run_once());
    ran.unwrap();
    assert!(calls.load(Ordering::SeqCst) == 1 && w.scheduler.last_error() == BUG);
    assert!(
        log.contains("ERROR bounty_board::scheduler: scheduled check crashed: db locked"),
        "{log}"
    );
    w.clock.advance(1.minute());
    assert!(!w.scheduler.check_due().unwrap());
    w.clock.advance(16.minutes());
    assert!(w.scheduler.check_due().unwrap());
}

#[test]
fn test_a_check_that_works_again_clears_the_crash_and_its_error() {
    let w = World::new();
    crash_checks(&w);
    w.scheduler.run_once().unwrap();
    w.check_switch.restore();
    w.site.pages(&[regionals_page()]);
    w.clock.advance(16.minutes());
    w.scheduler.run_once().unwrap();
    assert!(w.scheduler.last_error().is_empty() && w.scheduler.state().failed_check_at.is_none());
}

#[test]
fn test_a_failed_full_check_shows_in_the_header_until_one_succeeds() {
    let w = World::new();
    w.site
        .pages_fail(SourceError::Unreachable("offline".to_owned()));
    w.scheduler.run_once().unwrap();
    assert!(
        w.scheduler
            .last_error()
            .starts_with("Couldn't reach the One Piece site")
    );
    w.clock.advance(16.minutes());
    w.site.pages(&[regionals_page()]);
    w.scheduler.run_once().unwrap();
    assert_eq!(w.scheduler.last_error(), "");
}

/// Runs the worker's loop with `once` on a thread of its own until the scheduler stops.
fn looping(w: &World, once: impl Fn() + Send + Sync + 'static) -> Worker {
    let scheduler = w.scheduler.clone();
    Worker::spawn("test-loop", move || {
        scheduler.run_loop(&|_| {
            once();
            Ok(())
        });
    })
    .unwrap()
}

/// Set once `once` was called `times` times.
fn after(times: usize, done: &StopSignal) -> impl Fn() + Send + Sync + 'static {
    let (calls, done) = (AtomicUsize::new(0), done.clone());
    move || {
        if calls.fetch_add(1, Ordering::SeqCst) + 1 == times {
            done.set();
        }
    }
}

#[test]
fn regression_the_header_error_survives_the_next_ticks() {
    // The loop emptied `last_error` at every tick, so a store-search problem vanished within a minute while its
    // cause persisted.
    let w = World::new();
    w.update(|s| s.home = home());
    checked_once(&w);
    tcg_plus_down(&w);
    w.scheduler.trigger_stores_check();
    w.scheduler.run_once().unwrap();
    assert_eq!(w.scheduler.last_error(), STORE_DOWN);
    let done = StopSignal::new();
    let thread = looping(&w, after(3, &done));
    assert!(done.wait(WAIT));
    w.scheduler.stop(WAIT);
    assert!(thread.finished().wait(WAIT));
    assert_eq!(w.scheduler.last_error(), STORE_DOWN);
}

#[test]
fn test_the_store_error_clears_when_the_search_works_again() {
    let w = World::new();
    w.update(|s| s.home = home());
    checked_once(&w);
    tcg_plus_down(&w);
    w.scheduler.trigger_stores_check();
    w.scheduler.run_once().unwrap();
    w.store_source.returns(&[]);
    w.scheduler.trigger_stores_check();
    w.scheduler.run_once().unwrap();
    assert_eq!(w.scheduler.last_error(), "");
}

#[test]
fn test_errors_of_different_sources_are_shown_together_and_cleared_one_by_one() {
    let w = World::new();
    let scheduler = &w.scheduler;
    assert!(
        scheduler.set_error(Trouble::Stores, said("A."))
            && scheduler.set_error(Trouble::Products, said("B."))
    );
    assert_eq!(scheduler.last_error(), "A. B.");
    assert!(scheduler.set_error(Trouble::Stores, said("")) && scheduler.last_error() == "B.");
    assert!(!scheduler.set_error(Trouble::Stores, said(""))); // nothing changed
}

#[test]
fn test_a_loop_error_is_cleared_by_the_next_good_iteration() {
    let w = World::new();
    let (calls, done) = (Arc::new(AtomicUsize::new(0)), StopSignal::new());
    let (counted, finished) = (calls.clone(), done.clone());
    let scheduler = w.scheduler.clone();
    let thread = Worker::spawn("test-loop", move || {
        scheduler.run_loop(&|_| {
            assert!(counted.fetch_add(1, Ordering::SeqCst) > 0, "once");
            finished.set();
            Ok(())
        });
    })
    .unwrap();
    assert!(done.wait(WAIT));
    w.scheduler.stop(WAIT);
    assert!(thread.finished().wait(WAIT));
    assert_eq!(w.scheduler.last_error(), "");
}

#[test]
fn regression_concurrent_starts_make_one_lookup_thread() {
    // Checking whether the lookups ran and starting their thread were two steps without a lock: the main thread
    // and the worker could both start one, and two lookups at once break Nominatim's 1 request/s rule.
    let w = World::new();
    let hung = Hung::in_geocoding(&w);
    w.scheduler.delay_lookup_starts(Duration::from_millis(50)); // between the check and the start
    let gate = Barrier::new(6);
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                gate.wait();
                w.scheduler.start_lookups();
            });
        }
    });
    let built = w.scheduler.lookup_threads(); // every start has returned: a second thread would be built by now
    // the one thread runs the first lookups before the venues: under load it reaches them only later
    let started = hung.started.wait(WAIT);
    let running = !w.scheduler.wait_for_lookups(Duration::ZERO);
    let runs = hung.runs();
    hung.release.set();
    assert!(built == 1 && started && running && runs == 1);
    assert!(w.scheduler.wait_for_lookups(WAIT));
}

#[test]
fn regression_a_store_search_problem_during_an_ok_check_shows_in_the_header_until_the_next_check_clears_it()
 {
    // A full check that was ok cleared the check, stores and products errors alike, so a failing TCG+ search
    // never showed in the header.
    let w = World::new();
    w.update(|s| s.home = home());
    w.site.pages(&[regionals_page()]);
    tcg_plus_down(&w);
    w.scheduler.run_once().unwrap();
    assert_eq!(w.scheduler.last_error(), STORE_DOWN);
    w.store_source.returns(&[]);
    w.clock.advance(24.hours());
    w.scheduler.run_once().unwrap();
    assert_eq!(w.scheduler.last_error(), "");
}

#[test]
fn test_a_full_check_reports_each_sources_problem_apart() {
    let w = World::new();
    w.update(|s| s.home = home());
    w.site.pages(&[regionals_page()]);
    tcg_plus_down(&w);
    let report = w.run_check();
    assert!(
        report.outcome.ok
            && problem::said(report.stores_problem.as_ref()) == STORE_DOWN
            && report.products_problem.is_none()
    );
    assert!(report.outcome.error.contains(STORE_DOWN));
}

#[test]
fn test_a_failed_site_check_still_shows_the_store_problem_beside_its_own() {
    let w = World::new();
    w.update(|s| s.home = home());
    w.site
        .pages_fail(SourceError::Unreachable("site down".to_owned()));
    tcg_plus_down(&w);
    w.scheduler.run_once().unwrap();
    let shown = w.scheduler.last_error();
    assert!(
        shown.contains(STORE_DOWN) && shown.contains("Couldn't reach the One Piece site"),
        "{shown}"
    );
}

#[test]
fn test_an_ok_check_leaves_the_header_clear_of_a_problem_the_search_no_longer_has() {
    let w = World::new();
    w.scheduler.set_error(Trouble::Stores, said(STORE_DOWN));
    w.scheduler
        .set_error(Trouble::Products, said("Products: broken."));
    w.site.pages(&[regionals_page()]);
    w.scheduler.run_once().unwrap();
    assert_eq!(w.scheduler.last_error(), "");
}

// ------------------------------------------------------------------ the new-version check

/// The scheduler with a new-version check against a feed offering 99.0.0.
fn with_updates(w: &World) -> (Arc<UpdateChecker>, Arc<FakeReleaseFeed>) {
    let feed = Arc::new(FakeReleaseFeed::new(Ok(release("99.0.0"))));
    let settings: Arc<dyn SettingsRepository> = w.settings.clone();
    let checker = Arc::new(UpdateChecker::new(
        feed.clone(),
        settings,
        "0.16.1",
        Arc::new(w.clock.clone()),
    ));
    *w.versions.0.lock().unwrap() = Some(checker.clone());
    (checker, feed)
}

#[test]
fn test_an_iteration_checks_for_a_new_version_when_due_and_tells_the_listeners() {
    let w = World::new();
    let (checker, _) = with_updates(&w);
    let told = Arc::new(Mutex::new(Vec::new()));
    let (seen, asked) = (told.clone(), checker.clone());
    w.scheduler
        .subscribe(move || seen.lock().unwrap().push(asked.status().offered.is_some()));
    checked_once(&w);
    w.scheduler.run_once().unwrap();
    assert!(checker.status().offered.is_some() && told.lock().unwrap().last() == Some(&true));
}

/// The new-version check, noting in `order` when it runs.
struct Noted {
    checker: Arc<UpdateChecker>,
    order: Arc<Mutex<Vec<&'static str>>>,
}

impl VersionCheck for Noted {
    fn due(&self, now: Timestamp) -> bool {
        self.checker.due(now)
    }

    fn check(&self) {
        self.order.lock().unwrap().push("updates");
    }
}

#[test]
fn test_the_new_version_check_runs_after_the_event_check() {
    let w = World::new();
    let (checker, _) = with_updates(&w);
    let order = Arc::new(Mutex::new(Vec::new()));
    let (noted, real) = (order.clone(), w.check.clone());
    w.check_switch.replace(move || {
        noted.lock().unwrap().push("events");
        crate::check_site::SiteCheck::run(real.as_ref())
    });
    *w.versions.0.lock().unwrap() = Some(Arc::new(Noted {
        checker,
        order: order.clone(),
    }));
    w.site.pages(&[regionals_page()]);
    w.scheduler.run_once().unwrap();
    assert_eq!(*order.lock().unwrap(), ["events", "updates"]);
}

#[test]
fn test_the_new_version_check_waits_a_day() {
    let w = World::new();
    let (_, feed) = with_updates(&w);
    checked_once(&w);
    w.scheduler.run_once().unwrap();
    w.scheduler.run_once().unwrap();
    assert_eq!(feed.calls(), 1);
    w.clock.advance(24.hours());
    w.scheduler.run_once().unwrap();
    assert_eq!(feed.calls(), 2);
}

#[test]
fn test_with_the_switch_off_no_iteration_asks() {
    let w = World::new();
    let (_, feed) = with_updates(&w);
    w.update(|s| s.updates.check = false);
    checked_once(&w);
    w.scheduler.run_once().unwrap();
    assert_eq!(feed.calls(), 0);
}

#[test]
fn test_a_failed_new_version_check_leaves_the_event_check_and_the_header_alone() {
    let w = World::new();
    let (checker, feed) = with_updates(&w);
    feed.set(Err(SourceError::Unreachable(
        "https://api.test: HTTP 403 Forbidden".to_owned(),
    )));
    w.site.pages(&[regionals_page()]);
    w.scheduler.run_once().unwrap();
    assert!(w.scheduler.last_error().is_empty() && checker.status().error.is_some());
    let run = w.board.last_run().unwrap().expect("a run");
    assert!(run.outcome.expect("finished").ok);
}

#[test]
fn test_an_unlicensed_app_still_learns_of_new_versions() {
    let w = World::new();
    let (checker, _) = with_updates(&w);
    w.allowed.store(false, Ordering::SeqCst);
    w.scheduler.run_once().unwrap();
    assert!(checker.status().offered.is_some() && w.board.last_run().unwrap().is_none());
}

#[test]
fn regression_lookups_asked_for_while_a_round_runs_get_a_round_of_their_own() {
    // A check that ended while the start-up lookups still ran asked for lookups and was ignored: the tournaments
    // it had just stored got no place, price or pictures until the next check, a day later.
    let w = World::new();
    let hung = Hung::in_geocoding(&w);
    w.scheduler.start_lookups();
    assert!(hung.started.wait(WAIT));
    w.scheduler.start_lookups(); // as the check does when it ends: the first round is still running
    w.scheduler.start_lookups(); // however often it is asked meanwhile, one more round is enough
    hung.release.set();
    assert!(w.scheduler.wait_for_lookups(WAIT));
    assert_eq!(hung.runs(), 2);
    w.scheduler.start_lookups(); // and with none running, a new round starts as before
    assert!(w.scheduler.wait_for_lookups(WAIT));
    assert_eq!(hung.runs(), 3);
}

#[test]
fn test_no_second_round_starts_once_the_scheduler_is_stopping() {
    let w = World::new();
    let hung = Hung::in_geocoding(&w);
    w.scheduler.start_lookups();
    assert!(hung.started.wait(WAIT));
    w.scheduler.start_lookups();
    w.scheduler.halt();
    hung.release.set();
    assert!(w.scheduler.wait_for_lookups(WAIT));
    assert_eq!(hung.runs(), 1);
}

#[test]
fn test_a_lookup_round_that_crashes_outright_does_not_block_the_next() {
    let w = World::new();
    w.scheduler
        .run_lookups_with(|_, _, _| panic!("no threads left"));
    let (ended, log) = logs(|| {
        w.scheduler.start_lookups();
        w.scheduler.wait_for_lookups(WAIT)
    });
    assert!(
        ended && log.contains("the background lookups crashed: no threads left"),
        "{log}"
    );
    w.scheduler.run_lookups_with(side_by_side);
    let first = w.scheduler.lookup_threads();
    w.scheduler.start_lookups();
    assert_eq!(
        w.scheduler.lookup_threads(),
        first + 1,
        "a new round starts: the crashed one isn't still counted"
    );
    assert!(w.scheduler.wait_for_lookups(WAIT));
}

#[test]
fn unit_an_iteration_that_fails_asks_for_no_new_version() {
    let w = World::new();
    let (_, feed) = with_updates(&w);
    let broken = || StoreError::Failed("locked".to_owned());
    w.uow.fail_with(Some(broken()));
    let (ran, log) = logs(|| w.scheduler.run_once());
    assert_eq!(ran, Err(broken()));
    assert!(
        log.contains("reading the last check (") && log.contains("scheduler.rs:"),
        "what failed, and where: {log}"
    );
    assert_eq!(feed.calls(), 0);
    w.uow.fail_with(None);
    checked_once(&w);
    w.scheduler.run_once().unwrap();
    assert_eq!(feed.calls(), 1);
}
