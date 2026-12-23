/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.523349
+ Revised: 	2026/12/21 14:16:46.635303
*/

//! What Python raised and Rust returns: the database failing in a source, a lookup, the check or an iteration; a
//! bug while a crashed check is being ended; and the use cases writing in another language.

use super::check_site::first_run;
use super::store_events::{at_home, event, first_sync};
use super::support::{BUG, FEST, WAIT, panic_of, regionals_page, said, titled};
use super::world::World;
use crate::check_site::{CheckSite, SiteCheckParts};
use crate::problem;
use crate::products::{ProductParts, ProductWatch};
use crate::scheduler::{Trouble, Worker, always};
use crate::source_update::{SourceRefresh, SourceUpdate};
use bounty_board_core::clock::Clock;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::{logs, logs_at};
use bounty_board_core::store::StoreError;
use bounty_board_i18n::Translator;
use bounty_board_products::testing::product;
use jiff::ToSpan;
use std::sync::Arc;
use tracing::Level;

fn locked() -> StoreError {
    StoreError::Failed("locked".to_owned())
}

/// A source whose every read fails on the database.
struct Broken;

impl SourceRefresh for Broken {
    fn update(&self) -> Result<SourceUpdate, StoreError> {
        Err(locked())
    }
}

/// The world's check with other store events, in `translator`'s language.
fn check_with(
    w: &World,
    stores: Arc<dyn SourceRefresh>,
    translator: &'static Translator,
) -> CheckSite<super::world::uow::CheckUow> {
    let parts = SiteCheckParts {
        source: w.site.clone(),
        stores,
        products: w.products.clone(),
        outlet: w.outlet.clone(),
        timed: w.timed_switch.clone(),
        settings: w.settings.clone(),
        clock: Arc::new(w.clock.clone()),
    };
    CheckSite::new(w.uow.clone(), parts).with_translator(translator)
}

fn spanish() -> &'static Translator {
    let translator: &'static Translator = Box::leak(Box::new(Translator::bundled()));
    translator.choose("es");
    translator
}

#[test]
fn unit_the_database_failing_under_one_source_is_that_sources_problem_only() {
    let w = World::new();
    w.site.pages(&[regionals_page()]);
    let check = check_with(&w, Arc::new(Broken), bounty_board_i18n::shared());
    let (report, log) = logs_at(Level::ERROR, || check.check().unwrap());
    let problem = format!("Store events: {BUG}");
    assert!(report.outcome.ok && report.outcome.error == problem);
    assert_eq!(problem::said(report.stores_problem.as_ref()), problem);
    assert!(
        log.contains("failure.store_events failed: the database failed: locked"),
        "{log}"
    );
}

#[test]
fn unit_a_check_writes_in_its_translators_language() {
    let w = World::new();
    let check = check_with(&w, w.stores.clone(), spanish());
    w.site
        .pages_fail(SourceError::Unreachable("offline".to_owned()));
    let error = check.check().unwrap().outcome.error;
    let failure = SourceError::Unreachable("offline".to_owned());
    let source = bounty_board_core::failures::Source::OfficialSite;
    let expected = bounty_board_core::failures::failure_text_in(spanish(), &failure, source);
    assert_eq!(error, expected);
    assert!(error != super::support::SITE_DOWN, "{error}");
}

#[test]
fn unit_a_bug_sending_what_a_crashed_check_found_is_logged_and_the_run_still_ends() {
    let w = World::new();
    first_run(&w, None);
    w.site.pages(&[regionals_page(), titled(FEST, "Fest")]);
    w.site.on_tournament_pages.set(|_| panic!("first"));
    w.outlet.replace(|_| panic!("channel bug"));
    let (said, log) = logs_at(Level::ERROR, || panic_of(|| w.check.check()));
    assert_eq!(said, "first");
    assert!(
        log.contains("could not send the alerts found before the check crashed: channel bug"),
        "{log}"
    );
    let run = w.board.last_run().unwrap().unwrap();
    assert!(!run.outcome.unwrap().ok);
}

#[test]
fn unit_the_database_failing_in_an_iteration_is_returned_and_shown_by_the_loop() {
    let w = World::new();
    w.uow.fail_with(Some(locked()));
    assert_eq!(w.scheduler.run_once(), Err(locked()));
    assert_eq!(w.scheduler.start(), Err(locked()));
    let shown = bounty_board_core::stop::StopSignal::new();
    let told = shown.clone();
    w.scheduler.subscribe(move || told.set());
    let scheduler = w.scheduler.clone();
    let (thread, log) = logs(|| {
        let thread = Worker::spawn("test-loop", move || {
            scheduler.run_loop(&|s| s.run_once());
        })
        .unwrap();
        assert!(shown.wait(WAIT));
        w.scheduler.stop(WAIT);
        assert!(thread.finished().wait(WAIT));
        thread
    });
    assert_eq!(thread.name(), "test-loop");
    assert_eq!(w.scheduler.last_error(), BUG);
    assert!(
        log.contains("scheduler iteration failed: the database failed: locked"),
        "{log}"
    );
}

#[test]
fn unit_a_check_that_fails_on_the_database_backs_off_and_starts_no_lookups() {
    let w = World::new();
    w.check_switch.replace(|| Err(locked()));
    let ((), log) = logs(|| w.scheduler.run_once().unwrap());
    assert!(
        log.contains("scheduled check crashed: the database failed: locked"),
        "{log}"
    );
    assert_eq!(w.scheduler.last_error(), BUG);
    assert!(!w.scheduler.check_due().unwrap() && !w.scheduler.checking());
    assert_eq!(w.scheduler.lookup_threads(), 0);
}

#[test]
fn unit_a_lookup_that_fails_on_the_database_is_logged_and_refreshes_nothing() {
    let w = World::new();
    w.geocoding_switch.replace(|_| Err(locked()));
    let ((), log) = logs(|| {
        w.scheduler.start_lookups();
        assert!(w.scheduler.wait_for_lookups(WAIT));
    });
    assert!(
        log.contains("venue geocoding failed: the database failed: locked"),
        "{log}"
    );
}

#[test]
fn unit_a_source_read_alone_that_fails_is_no_longer_shown_as_being_read() {
    let w = World::new();
    first_run(&w, None);
    w.product_source.on_read.set(|_| panic!("parser bug"));
    w.scheduler.trigger_products_check();
    assert_eq!(panic_of(|| w.scheduler.run_once()), "parser bug");
    assert!(!w.scheduler.checking_products());
}

#[test]
fn unit_a_problem_worded_anew_replaces_the_one_shown() {
    let w = World::new();
    w.scheduler.set_error(Trouble::Stores, said("A."));
    w.scheduler.set_error(Trouble::Products, said("B."));
    assert!(w.scheduler.set_error(Trouble::Stores, said("C.")));
    assert_eq!(w.scheduler.last_error(), "C. B.");
}

#[test]
fn unit_a_thread_that_panicked_is_logged_when_reaped() {
    let ((), log) = logs(|| {
        let mut thread = Worker::spawn("doomed", || panic!("out of luck")).unwrap();
        assert!(thread.finished().wait(WAIT));
        thread.reap();
        thread.reap(); // reaped once: the second finds nothing left
    });
    assert_eq!(
        log.matches("thread doomed ended with a panic: out of luck")
            .count(),
        1,
        "{log}"
    );
}

#[test]
fn unit_with_no_licence_asked_the_app_may_always_work() {
    assert!(always()());
}

#[test]
fn unit_registration_openings_follow_their_switch() {
    let w = at_home();
    let opens = w.clock.now() + 20.minutes();
    first_sync(&w, &[event(1, |e| e.registration_opens_at = Some(opens))]);
    assert_eq!(w.stores.due_alerts().unwrap().len(), 1);
    w.update(|s| s.alerts.registration_opening = false);
    assert!(w.stores.due_alerts().unwrap().is_empty());
}

#[test]
fn unit_a_slow_product_read_is_stored_at_the_time_it_began() {
    let w = World::new();
    let began = w.clock.now();
    let clock = w.clock.clone();
    w.product_source
        .on_read
        .set(move |_| clock.advance(2.minutes()));
    w.product_source.returns(&[product()]);
    w.products.read().unwrap();
    assert_eq!(w.products.last_read().unwrap(), Some(began));
    assert_eq!(w.products.listing().unwrap()[0].first_seen, began);
}

#[test]
fn unit_the_product_list_is_worded_in_its_translators_language() {
    let w = World::new();
    w.product_source
        .fails(SourceError::Unreachable("down".to_owned()));
    let parts = ProductParts {
        source: w.product_source.clone(),
        settings: w.settings.clone(),
        clock: Arc::new(w.clock.clone()),
    };
    let products = ProductWatch::new(w.uow.clone(), parts).with_translator(spanish());
    let problem = products.read().unwrap().problem_text();
    let said = spanish().t("failure.products", &[("error", &products.problem())]);
    assert_eq!(problem, said);
    assert!(!problem.starts_with("Product list: "), "{problem}");
}

/// The Products tab words it at every frame: it changes with the language, like everything else on screen.
#[test]
fn unit_why_the_product_list_was_not_read_follows_a_change_of_language() {
    let w = World::new();
    w.product_source
        .fails(SourceError::Unreachable("down".to_owned()));
    let parts = ProductParts {
        source: w.product_source.clone(),
        settings: w.settings.clone(),
        clock: Arc::new(w.clock.clone()),
    };
    let translator = spanish();
    let products = ProductWatch::new(w.uow.clone(), parts).with_translator(translator);
    products.read().unwrap();
    let before = products.problem();
    assert!(before.starts_with("La web de One Piece"), "{before}");
    translator.choose("en");
    let after = products.problem();
    assert!(
        after.starts_with("Couldn't reach the One Piece site"),
        "{after}"
    );
    w.product_source.returns(&[product()]);
    products.read().unwrap();
    assert_eq!(products.problem(), "");
}

#[test]
fn unit_diagnostics_name_the_language_picked() {
    let w = World::new();
    let tmp = tempfile::tempdir().unwrap();
    let zip = |name: &str| {
        let target = tmp.path().join(name);
        let logs = tmp.path().join("nowhere");
        super::diagnostics::diagnostics(&w, logs)
            .build(&target)
            .unwrap();
        super::diagnostics::text(&super::diagnostics::unzip(&target), "about.txt")
    };
    assert!(zip("system.zip").contains("language system\n"));
    w.update(|s| s.language = "gl".to_owned());
    assert!(zip("gl.zip").contains("language gl\n"));
}
