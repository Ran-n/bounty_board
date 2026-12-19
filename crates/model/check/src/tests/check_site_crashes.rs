/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.593124
+ Revised: 	2026/12/19 23:21:45.878867
*/

//! The site check's sources read side by side, and the check under bugs and failures (Python's
//! `tests/application/test_check_site.py`, second part): what was found still goes out, the run still ends, a
//! broken layout warns once per outage.

use super::check_site::first_run;
use super::support::{
    BUG, Barrier, FEST, OTHER, WAIT, kind_of, only, panic_of, regionals_page, titled,
};
use super::world::World;
use bounty_board_core::events::Regional;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::StoreError;
use bounty_board_core::testing::{REG_URL, regional};
use bounty_board_events::EventSource;
use bounty_board_products::Product;
use bounty_board_products::testing::product;
use bounty_board_stores::testing::home;
use jiff::ToSpan;
use std::sync::{Arc, Mutex};
use tracing::Level;

fn add_page(w: &World, page: bounty_board_core::events::EventPage) {
    let mut pages = w.site.listed();
    pages.push(page);
    w.site.pages(&pages);
}

fn treasure() -> Regional {
    Regional {
        organizer: "Treasure".to_owned(),
        page_url: OTHER.to_owned(),
        link: "https://reg.test/9".to_owned(),
        ..regional()
    }
}

#[test]
fn test_store_events_products_and_the_event_list_are_read_at_once() {
    let w = World::new();
    w.update(|s| s.home = home());
    let barrier = Arc::new(Barrier::new(3));
    let (a, b, c) = (barrier.clone(), barrier.clone(), barrier.clone());
    w.store_source.on_search.set(move |_| a.wait());
    w.product_source.on_read.set(move |_| b.wait());
    w.site.on_pages.set(move |_| c.wait());
    let report = first_run(&w, None);
    assert!(
        report.outcome.ok && !w.store_source.searched().is_empty(),
        "{report:?}"
    );
    assert!(!barrier.broken());
}

#[test]
fn test_tournament_pages_are_read_side_by_side() {
    let w = World::new();
    first_run(&w, None);
    w.site.regionals(OTHER, &[treasure()]);
    let barrier = Arc::new(Barrier::new(2));
    let waiting = barrier.clone();
    w.site.on_regionals.set(move |_| waiting.wait());
    assert_eq!(w.run_check().outcome.regionals_found, 2);
    assert!(!barrier.broken());
}

#[test]
fn test_unreadable_tournament_pages_are_reported_in_the_sites_order() {
    let w = World::new();
    first_run(&w, None);
    let timeout = || SourceError::Unreachable("timeout".to_owned());
    w.site.regionals_fail(REG_URL, timeout());
    w.site.regionals_fail(OTHER, timeout());
    let first = w.site.inner.tournament_pages(&w.site.listed())[0].clone();
    let other_done = StopSignal::new();
    let done = other_done.clone();
    w.site.on_regionals.set(move |url| {
        if url == first {
            assert!(done.wait(WAIT), "ends last for certain, not just usually");
        } else {
            done.set();
        }
    });
    let error = w.run_check().outcome.error;
    let place = |page: &str| {
        error
            .find(page)
            .unwrap_or_else(|| panic!("{page}: {error}"))
    };
    assert!(place("Regionals A") < place("Treasure Cup"), "{error}");
}

#[test]
fn test_new_pages_locations_are_read_side_by_side() {
    let w = World::new();
    first_run(&w, None);
    let fests: Vec<String> = (1..=2)
        .map(|n| format!("https://example.test/events/fest-{n}.html"))
        .collect();
    for (n, url) in fests.iter().enumerate() {
        add_page(&w, kind_of(url, &format!("Fest {n}"), "Convention Event"));
        w.site
            .locations(url, Ok(vec![format!("Hall {n}, Essen, Germany")]));
    }
    let barrier = Arc::new(Barrier::new(2));
    let waiting = barrier.clone();
    w.site.on_locations.set(move |_| waiting.wait());
    w.run_check();
    let mut located = w.site.located();
    located.sort();
    assert_eq!(located, fests);
}

#[test]
fn regression_a_bug_reading_the_products_still_finishes_the_check() {
    // Read side by side, one source's bug raised out of the check: the run was never finished (so the scheduler
    // checked again every minute) and the alerts the other sources had already stored were never sent.
    let w = World::new();
    w.product_source.on_read.set(|_| panic!("parser bug"));
    let (report, log) = logs_at(Level::ERROR, || first_run(&w, None));
    assert!(report.outcome.ok);
    assert_eq!(report.outcome.error, format!("Product list: {BUG}"));
    assert!(w.board.last_run().unwrap().unwrap().finished_at.is_some());
    assert!(
        log.contains("failure.products failed") && log.contains("parser bug"),
        "{log}"
    );
}

#[test]
fn regression_a_bug_reading_the_event_list_still_sends_the_products_alerts() {
    let w = World::new();
    first_run(&w, None);
    w.product_source.returns(&[product()]);
    w.run_check();
    let sent = w.notifier.sent().len();
    let op19 = Product {
        link: "https://example.test/products/op19.html".to_owned(),
        title: "OP-19".to_owned(),
        ..product()
    };
    w.product_source.returns(&[product(), op19]);
    w.site.on_pages.set(|_| panic!("bug"));
    let (report, log) = logs_at(Level::ERROR, || w.run_check());
    assert!(
        !report.outcome.ok && report.outcome.error == BUG,
        "{report:?}"
    );
    assert!(w.board.last_run().unwrap().unwrap().finished_at.is_some());
    let messages = w.notifier.sent();
    assert_eq!(messages.len(), sent + 1);
    assert!(
        messages
            .last()
            .unwrap()
            .headlines
            .join("\n")
            .contains("OP-19")
    );
    assert!(log.contains("site check failed"), "{log}");
}

#[test]
fn regression_a_crash_while_recording_still_ends_the_run_and_sends_what_was_found() {
    // An unexpected error after the run began (a database error, a bug) escaped with the run never finished, so
    // the scheduler (which saw no failed run) checked again every minute; and the page alerts whose changes were
    // already stored were lost for good.
    let w = World::new();
    first_run(&w, None);
    w.clock.advance(7.hours());
    add_page(&w, titled(FEST, "Fest"));
    w.site.on_tournament_pages.set(|_| panic!("db gone"));
    let (said, log) = logs_at(Level::ERROR, || panic_of(|| w.check.check()));
    assert_eq!(said, "db gone");
    let run = w.board.last_run().unwrap().unwrap();
    let outcome = run.outcome.unwrap();
    assert!(run.finished_at.is_some() && !outcome.ok && outcome.error == BUG);
    assert!(w.kinds().contains(&"new_event".to_owned()));
    assert!(
        log.contains("ERROR bounty_board::check_site: site check crashed: db gone"),
        "{log}"
    );
}

#[test]
fn test_a_crash_on_the_first_run_sends_no_per_page_alerts() {
    let w = World::new();
    w.site.pages(&[regionals_page()]);
    w.site.on_tournament_pages.set(|_| panic!("db gone"));
    panic_of(|| w.check.check());
    assert!(w.board.last_run().unwrap().unwrap().finished_at.is_some());
    assert!(w.kinds().is_empty());
}

#[test]
fn unit_a_database_failure_while_recording_is_returned_after_ending_what_it_can() {
    let w = World::new();
    first_run(&w, None);
    let uow = w.uow.clone();
    w.site.on_tournament_pages.set(move |_| {
        uow.fail_with(Some(StoreError::Failed("locked".to_owned())));
    });
    let (failed, log) = logs_at(Level::ERROR, || w.check.check());
    assert_eq!(failed, Err(StoreError::Failed("locked".to_owned())));
    assert!(
        log.contains("site check crashed: the database failed: locked"),
        "{log}"
    );
    assert!(
        log.contains("could not end site check run 2: the database failed: locked"),
        "{log}"
    );
    assert!(
        log.contains(&format!("recording tournament page {REG_URL} ("))
            && log.contains("pages.rs:"),
        "what failed, and where: {log}"
    );
}

#[test]
fn unit_a_tournament_page_missing_from_the_event_list_is_a_bug() {
    let w = World::new();
    first_run(&w, None);
    w.site.reads_also(FEST);
    let (said, log) = logs_at(Level::ERROR, || panic_of(|| w.check.check()));
    let expected = format!("tournament page {FEST} isn't in the event list");
    assert_eq!(said, expected);
    assert!(log.contains(&expected), "{log}");
    let outcome = w.board.last_run().unwrap().unwrap().outcome.unwrap();
    assert!(!outcome.ok && outcome.error == BUG);
}

#[test]
fn test_alerts_are_not_sent_twice_when_the_crash_comes_during_dispatch() {
    let w = World::new();
    first_run(&w, None);
    add_page(&w, titled(FEST, "Fest"));
    let calls = Arc::new(Mutex::new(0));
    let counted = calls.clone();
    w.outlet.replace(move |_| {
        *counted.lock().unwrap() += 1;
        panic!("channel bug")
    });
    assert_eq!(panic_of(|| w.check.check()), "channel bug");
    assert_eq!(*calls.lock().unwrap(), 1);
    assert!(w.board.last_run().unwrap().unwrap().finished_at.is_some());
}

#[test]
fn test_a_failure_while_ending_the_run_is_logged_and_the_first_error_raised() {
    let w = World::new();
    w.site.pages(&[regionals_page()]);
    let uow = w.uow.clone();
    w.site.on_tournament_pages.set(move |_| {
        uow.fail_with(Some(StoreError::Failed("disk".to_owned())));
        panic!("first")
    });
    let (said, log) = logs_at(Level::ERROR, || panic_of(|| w.check.check()));
    assert_eq!(said, "first");
    assert!(log.contains("could not end site check run"), "{log}");
}

#[test]
fn regression_a_bug_on_one_tournament_page_is_that_pages_problem_only() {
    // `outcome.result()` raised a non-source error out of the whole check; now only that page is reported.
    let w = World::new();
    first_run(&w, None);
    w.site.regionals(OTHER, &[treasure()]);
    w.site.on_regionals.set(|url| {
        assert!(url != REG_URL, "parser bug");
    });
    let (report, log) = logs_at(Level::ERROR, || w.run_check());
    assert!(report.outcome.ok);
    assert_eq!(report.outcome.error, format!("Regionals A: {BUG}"));
    assert_eq!(report.outcome.regionals_found, 1, "the other page went on");
    assert!(
        log.contains("ERROR") && log.contains("failed: parser bug"),
        "{log}"
    );
}

/// Runs the check once per entry (a broken layout, or a healthy site) 20 minutes apart.
fn layout_runs(w: &World, broken: &[bool]) {
    for broken in broken {
        if *broken {
            w.site
                .pages_fail(SourceError::Layout("no cards".to_owned()));
        } else {
            w.site.pages(&[regionals_page()]);
        }
        w.run_check();
        w.clock.advance(20.minutes());
    }
}

fn warnings(w: &World) -> usize {
    w.kinds().iter().filter(|k| *k == "site_warning").count()
}

#[test]
fn regression_a_broken_layout_warns_once_per_outage() {
    // The site warning was sent again at every retry (every 15 minutes) for as long as the layout stayed broken.
    let w = World::new();
    layout_runs(&w, &[true, true, true]);
    assert_eq!(warnings(&w), 1);
}

#[test]
fn test_a_broken_layout_warns_again_after_the_site_recovered() {
    let w = World::new();
    layout_runs(&w, &[true, false, true]);
    assert_eq!(warnings(&w), 2);
}

#[test]
fn test_a_broken_layout_warns_again_when_the_previous_failure_was_another() {
    let w = World::new();
    w.site
        .pages_fail(SourceError::Unreachable("offline".to_owned()));
    w.run_check();
    w.clock.advance(20.minutes());
    layout_runs(&w, &[true]);
    assert_eq!(warnings(&w), 1);
}

#[test]
fn test_a_repeated_layout_warning_is_logged_not_sent() {
    let w = World::new();
    layout_runs(&w, &[true]);
    let ((), log) = logs_at(Level::INFO, || layout_runs(&w, &[true]));
    assert!(log.contains("already sent for this outage"), "{log}");
}

#[test]
fn regression_locations_are_read_only_for_pages_the_keywords_let_through() {
    // The venues of every new page were fetched, including those of pages whose alert the keywords drop.
    let w = World::new();
    first_run(&w, None);
    w.update(|s| s.event_keywords = vec!["fest".to_owned()]);
    add_page(&w, titled(FEST, "Fest"));
    add_page(
        &w,
        titled("https://example.test/events/cup.html", "Some Cup"),
    );
    w.site
        .locations(FEST, Ok(vec!["Hall, Essen, Germany".to_owned()]));
    w.run_check();
    assert_eq!(w.site.located(), [FEST]);
}

#[test]
fn regression_a_page_that_never_had_prizes_does_not_warn_every_check() {
    // "no prize table parsed" was a WARNING at every check, for pages that never have a table.
    let w = World::new();
    w.site.prizes(REG_URL, Vec::new());
    first_run(&w, None);
    let (_, log) = logs_at(Level::DEBUG, || w.run_check());
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("no prize table"))
        .collect();
    assert!(!lines.is_empty(), "{log}");
    assert!(lines.iter().all(|l| l.contains("DEBUG")), "{lines:?}");
}

#[test]
fn test_a_page_that_lost_its_prize_table_warns() {
    let w = World::new();
    first_run(&w, None);
    w.site.prizes(REG_URL, Vec::new());
    let (_, log) = logs_at(Level::WARN, || w.run_check());
    assert!(
        log.lines()
            .any(|l| l.contains("no prize table") && l.contains("WARN")),
        "{log}"
    );
}

#[test]
fn regression_alerts_that_cannot_be_sent_after_a_crash_are_logged_and_the_run_still_ends() {
    let w = World::new();
    first_run(&w, None);
    w.clock.advance(7.hours());
    add_page(&w, titled(FEST, "Fest"));
    w.site.on_tournament_pages.set(|_| panic!("db gone"));
    w.outlet
        .replace(|_| Err(StoreError::Failed("channel down".to_owned())));
    let (said, log) = logs_at(Level::ERROR, || panic_of(|| w.check.check()));
    assert_eq!(said, "db gone");
    let run = w.board.last_run().unwrap().unwrap();
    let outcome = run.outcome.unwrap();
    assert!(run.finished_at.is_some() && !outcome.ok && outcome.error == BUG);
    let line = only(
        log.lines()
            .filter(|l| l.contains("could not send the alerts found before")),
    );
    assert!(
        line.contains("ERROR bounty_board::check_site") && line.contains("channel down"),
        "{line}"
    );
}

#[test]
fn regression_a_bug_reading_one_new_pages_location_still_alerts_every_new_page() {
    // Anything but a source's failure ended the check after the new pages were stored: their alerts were never
    // sent, and the next check no longer saw them as new.
    let w = World::new();
    first_run(&w, None);
    let cup = "https://example.test/events/cup.html";
    add_page(&w, kind_of(FEST, "Fest", "Convention Event"));
    add_page(&w, kind_of(cup, "Cup", "Cup"));
    w.site.on_locations.set(|url| {
        assert!(url != FEST, "a page layout the parser didn't expect");
    });
    w.site
        .locations(cup, Ok(vec!["Messe Essen, Germany".to_owned()]));
    let (report, log) = logs_at(Level::ERROR, || w.run_check());
    assert!(report.outcome.ok);
    let new = w.kinds().iter().filter(|k| *k == "new_event").count();
    assert_eq!(new, 2, "the page whose location failed is announced too");
    assert!(
        log.contains(&format!("reading the location of {FEST} failed")),
        "{log}"
    );
}
