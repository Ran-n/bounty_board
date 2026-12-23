/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.513010
+ Revised: 	2026/12/23 15:00:14.068497
*/

//! The site check (Python's `tests/application/test_check_site.py`, first part): the first run's summary,
//! batched alerts, locations, missed venues, changes and removals, filters, failures and prizes.

use super::support::{BUG, FEST, OTHER, SITE_DOWN, at, kind_of, only, regionals_page, titled};
use super::world::World;
use crate::check_site::CheckReport;
use bounty_board_core::events::Regional;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::testing::{REG_URL, regional};
use bounty_board_events::{PrizeTier, prizes::PRIZES_FIELD};
use jiff::ToSpan;

/// The first check: the Regionals page listing `regionals` (the fakes' one when `None`) and a Treasure Cup page.
pub fn first_run(w: &World, regionals: Option<&[Regional]>) -> CheckReport {
    w.site
        .pages(&[regionals_page(), titled(OTHER, "Treasure Cup")]);
    w.site
        .regionals(REG_URL, regionals.unwrap_or(&[regional()]));
    w.run_check()
}

/// Adds `page` to the event list.
fn add_page(w: &World, page: bounty_board_core::events::EventPage) {
    let mut pages = w.site.listed();
    pages.push(page);
    w.site.pages(&pages);
}

#[test]
fn test_first_run_sends_one_summary() {
    let w = World::new();
    let report = first_run(&w, None);
    assert!(report.first_run && report.outcome.ok);
    assert_eq!(
        (report.outcome.pages_found, report.outcome.regionals_found),
        (2, 1)
    );
    let sent = w.notifier.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(w.kinds(), ["summary"]);
    assert!(
        sent[0].title.contains("1 upcoming tournament"),
        "{}",
        sent[0].title
    );
}

#[test]
fn test_second_run_without_changes_is_quiet() {
    let w = World::new();
    first_run(&w, None);
    let report = w.run_check();
    assert!(!report.first_run && report.outcome.alerts == 0);
    assert_eq!(w.notifier.sent().len(), 1);
}

#[test]
fn test_new_page_and_new_regional_are_batched_in_one_message() {
    let w = World::new();
    first_run(&w, None);
    add_page(&w, titled(FEST, "Fest London"));
    w.site.add_regional(REG_URL, at("PECO", "Rungis, France"));
    w.run_check();
    let sent = w.notifier.sent();
    assert_eq!(sent.last().unwrap().title, "Bounty Board: 2 event updates");
    let mut newest: Vec<String> = w.kinds()[..2].to_vec();
    newest.sort();
    assert_eq!(newest, ["new_event", "new_regional"]);
}

#[test]
fn test_new_page_alert_says_where_it_is() {
    let w = World::new();
    first_run(&w, None);
    assert!(
        w.site.located().is_empty(),
        "the summary needs no locations"
    );
    add_page(&w, kind_of(FEST, "Fest", "Convention Event"));
    let essen = "Messe Essen, Messeplatz 1, 45131 Essen, Germany";
    w.site.locations(FEST, Ok(vec![essen.to_owned()]));
    w.run_check();
    assert_eq!(w.site.located(), [FEST], "only the new page is read");
    let n = &w.notifications()[0];
    assert!(
        n.kind == "new_event" && n.title.ends_with("Essen, Germany"),
        "{n:?}"
    );
    assert!(n.body.contains(essen));
}

#[test]
fn test_unreadable_location_still_alerts_the_new_page() {
    let w = World::new();
    first_run(&w, None);
    add_page(&w, kind_of(FEST, "Fest", "Convention Event"));
    w.site
        .locations(FEST, Err(SourceError::Unreachable("timeout".to_owned())));
    let ((), log) = logs_at(tracing::Level::WARN, || {
        w.run_check();
    });
    let n = &w.notifications()[0];
    // with a line saying the location is unknown
    assert!(
        n.kind == "new_event" && n.body.lines().count() == 5,
        "{n:?}"
    );
    assert!(log.contains("could not read the location"), "{log}");
}

#[test]
fn test_locations_are_not_read_when_new_event_alerts_are_off() {
    let w = World::new();
    first_run(&w, None);
    w.update(|s| s.alerts.new_events = false);
    add_page(&w, titled(FEST, "Fest"));
    w.run_check();
    assert!(w.site.located().is_empty());
}

#[test]
fn test_missed_venues_warn_once_per_page_and_fail_every_run() {
    let w = World::new();
    first_run(&w, None);
    w.site.missed(REG_URL, 2);
    let (report, log) = logs_at(tracing::Level::WARN, || {
        let first = w.run_check();
        let warnings: Vec<_> = w
            .notifications()
            .into_iter()
            .filter(|n| n.kind == "site_warning")
            .collect();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].link, REG_URL);
        let again = w.run_check();
        (first, again)
    });
    assert!(
        report
            .0
            .outcome
            .error
            .contains("2 venues on “Regionals A” couldn't be read."),
        "{}",
        report.0.outcome.error
    );
    // still reported, and logged, every run...
    assert!(report.1.outcome.error.contains("couldn't be read"));
    assert_eq!(log.matches("could not be parsed").count(), 2, "{log}");
    // ...but alerted once
    assert_eq!(w.kinds().iter().filter(|k| *k == "site_warning").count(), 1);
}

#[test]
fn regression_a_tournament_whose_venue_couldnt_be_read_isnt_told_as_removed() {
    let w = World::new();
    first_run(&w, Some(&[regional(), at("NoHEROES", "Munich, Germany")]));
    w.site.regionals(REG_URL, &[regional()]);
    w.site.missed(REG_URL, 1);
    w.run_check();
    assert!(!w.kinds().iter().any(|kind| kind == "regional_removed"));
    w.site.missed(REG_URL, 0);
    w.run_check();
    assert_eq!(w.kinds()[0], "regional_removed", "gone once all are read");
}

#[test]
fn test_missed_venues_are_alerted_on_the_first_run_too() {
    let w = World::new();
    w.site.missed(REG_URL, 1);
    first_run(&w, None);
    let mut kinds = w.kinds();
    kinds.sort();
    assert_eq!(kinds, ["site_warning", "summary"]);
}

#[test]
fn test_page_listing_nothing_with_venues_named_is_a_problem() {
    let w = World::new();
    first_run(&w, Some(&[]));
    w.site.missed(REG_URL, 1);
    let error = w.run_check().outcome.error;
    assert!(
        error.contains("1 venue on “Regionals A” couldn't be read."),
        "{error}"
    );
}

#[test]
fn test_changes_and_removals() {
    let w = World::new();
    first_run(&w, Some(&[regional(), at("NoHEROES", "Munich, Germany")]));
    w.clock.advance(7.hours());
    w.site.pages(&[regionals_page()]); // treasure cup page gone
    w.site
        .regionals(REG_URL, &[super::support::dated("December 5-6, 2026")]);
    w.run_check();
    let mut newest: Vec<String> = w.kinds()[..3].to_vec();
    newest.sort();
    assert_eq!(
        newest,
        ["event_removed", "regional_changed", "regional_removed"]
    );
}

#[test]
fn test_regions_and_keywords_filter_alerts() {
    let w = World::new();
    first_run(&w, None);
    w.update(|s| s.event_keywords = vec!["fest".to_owned()]);
    add_page(
        &w,
        titled("https://example.test/events/cup.html", "Some Cup"),
    );
    let far = Regional {
        region: "Oceania".to_owned(),
        ..at("TAK", "Sydney")
    };
    w.site.add_regional(REG_URL, far);
    assert_eq!(w.run_check().outcome.alerts, 0);
}

#[test]
fn test_alert_toggles_are_respected() {
    let w = World::new();
    first_run(&w, None);
    w.update(|s| s.alerts.new_regionals = false);
    w.site.add_regional(REG_URL, at("PECO", "Rungis, France"));
    assert_eq!(w.run_check().outcome.alerts, 0);
}

#[test]
fn test_site_layout_change_alerts_and_fails_run() {
    let w = World::new();
    w.site
        .pages_fail(SourceError::Layout("no cards".to_owned()));
    let report = w.run_check();
    let layout =
        "The One Piece site sent an answer the app doesn't understand; the site may have changed.";
    assert!(
        !report.outcome.ok && report.outcome.error.starts_with(layout),
        "{report:?}"
    );
    assert_eq!(w.kinds(), ["site_warning"]);
    assert!(w.notifications()[0].body.starts_with(layout));
}

#[test]
fn test_network_failure_fails_quietly() {
    let w = World::new();
    w.site
        .pages_fail(SourceError::Unreachable("offline".to_owned()));
    let report = w.run_check();
    assert!(!report.outcome.ok && w.notifications().is_empty());
    let last = w.board.last_run().unwrap().unwrap();
    assert_eq!(last.outcome.unwrap().error, SITE_DOWN);
}

#[test]
fn test_failed_regionals_page_is_reported_but_others_continue() {
    let w = World::new();
    first_run(&w, None);
    w.site
        .regionals_fail(REG_URL, SourceError::Unreachable("timeout".to_owned()));
    let report = w.run_check();
    assert!(report.outcome.ok);
    assert_eq!(report.outcome.error, format!("Regionals A: {SITE_DOWN}"));
    assert!(w.board.regionals().unwrap()[0].removed_at.is_none());
}

#[test]
fn test_empty_regionals_page_never_wipes_known_events() {
    let w = World::new();
    first_run(&w, None);
    w.site.regionals(REG_URL, &[]);
    let report = w.run_check();
    let said = "No tournaments could be read on “Regionals A”, which listed some before";
    assert!(
        report.outcome.error.contains(said),
        "{}",
        report.outcome.error
    );
    assert!(w.board.regionals().unwrap()[0].removed_at.is_none());
}

#[test]
fn test_page_that_never_listed_regionals_is_not_a_problem() {
    let w = World::new();
    first_run(&w, Some(&[]));
    assert_eq!(w.run_check().outcome.error, "");
}

#[test]
fn test_prizes_are_stored_per_regionals_page() {
    let w = World::new();
    first_run(&w, None);
    let view = only(w.board.regionals().unwrap());
    assert_eq!(view.prizes.last().unwrap().label, "Champion");
}

#[test]
fn test_a_page_without_prizes_keeps_the_stored_ones() {
    let w = World::new();
    first_run(&w, None);
    w.site.prizes(REG_URL, Vec::new());
    let report = w.run_check();
    let view = only(w.board.regionals().unwrap());
    assert!(report.outcome.ok);
    assert_eq!(view.prizes.last().unwrap().label, "Champion");
}

#[test]
fn test_new_prize_table_replaces_the_old_one() {
    let w = World::new();
    first_run(&w, None);
    let table = vec![PrizeTier::new("Top 4", &["Promo"])];
    w.site.prizes(REG_URL, table.clone());
    w.run_check();
    assert_eq!(only(w.board.regionals().unwrap()).prizes, table);
}

#[test]
fn test_changed_prizes_are_kept_in_the_history() {
    let w = World::new();
    first_run(&w, None);
    let id = w.board.regionals().unwrap()[0].id;
    assert!(
        w.board.changes(id).unwrap().is_empty(),
        "first prizes are not a change"
    );
    w.clock.advance(1.hour());
    w.site
        .prizes(REG_URL, vec![PrizeTier::new("Champion", &["Trophy"])]);
    w.run_check();
    let view = only(w.board.regionals().unwrap());
    let changes = w.board.changes(view.id).unwrap();
    assert_eq!(changes.len(), 1);
    let (at, change) = &changes[0];
    assert!(change.field == PRIZES_FIELD && change.new == "Champion: Trophy");
    assert!(change.old.contains("Promotion Playmat"));
    let now = bounty_board_core::clock::Clock::now(&w.clock);
    assert!(view.last_changed_at == Some(*at) && *at == now);
}

#[test]
fn test_unchanged_or_missing_prizes_leave_no_history() {
    let w = World::new();
    first_run(&w, None);
    w.run_check();
    w.site.prizes(REG_URL, Vec::new());
    w.run_check();
    let id = w.board.regionals().unwrap()[0].id;
    assert!(w.board.changes(id).unwrap().is_empty());
}

#[test]
fn unit_the_bug_wording_is_the_apps() {
    // the words every bug below reads as, from the catalog
    let words =
        bounty_board_core::failures::unexpected_failure_text(&crate::bug::Bug("x".to_owned()));
    assert_eq!(words, BUG);
}
