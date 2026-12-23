/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.449195
+ Revised: 	2026/12/16 04:46:16.449195
*/

//! Event pages and tournaments, with their history, and the unit of work around them.

use super::{Scratch, committed, failing, ok, seed, stored_pages, t0, t1};
use bounty_board_core::diff::{Diff, Match, diff_pages, diff_regionals};
use bounty_board_core::events::{EventPage, FieldChange, Regional};
use bounty_board_core::store::{StoreError, UnitOfWork};
use bounty_board_core::testing::{REG_URL, page, regional};
use bounty_board_events::ports::Events;
use bounty_board_stores::ports::TournamentVenues;
use std::collections::BTreeMap;

#[test]
fn test_pages_round_trip_with_changes_and_removal() {
    let scratch = Scratch::new();
    let (a, b) = (page("u/a"), page("u/b"));
    committed(&scratch, |work| {
        assert!(ok(work.events().is_empty()));
        ok(work
            .events()
            .apply_page_diff(&diff_pages(&[], &[a, b]), t0()));
    });
    let renamed = EventPage {
        title: "Renamed".to_owned(),
        ..page("u/a")
    };
    committed(&scratch, |work| {
        let stored = stored_pages(work);
        ok(work
            .events()
            .apply_page_diff(&diff_pages(&stored, &[renamed]), t1()));
    });
    let mut work = scratch.work();
    let tracked: BTreeMap<String, _> = ok(work.events().pages())
        .into_iter()
        .map(|t| (t.page.url.clone(), t))
        .collect();
    let stored = ok(work.events().stored_pages());
    assert!(tracked["u/a"].page.title == "Renamed" && tracked["u/a"].last_changed_at == Some(t1()));
    assert!(tracked["u/b"].removed_at == Some(t1()) && stored["u/b"].removed);
    assert_eq!(tracked["u/a"].first_seen, t0());
}

#[test]
fn test_page_changes_are_added_and_listed_newest_first() {
    let scratch = Scratch::new();
    let a = page("u/a");
    committed(&scratch, |work| {
        let events = work.events();
        ok(events.apply_page_diff(&diff_pages(&[], std::slice::from_ref(&a)), t0()));
        let first = FieldChange::new("prizes", "Top 8: Pack", "Top 8: Promo");
        ok(events.add_page_changes(&a.url, &[first], t0()));
        let second = FieldChange::new("prizes", "Top 8: Promo", "Top 8: Mat");
        ok(events.add_page_changes(&a.url, &[second], t1()));
    });
    let mut work = scratch.work();
    let history = ok(work.events().page_changes(&a.url));
    let tracked = ok(work.events().pages());
    assert_eq!(ok(work.events().page_changes("u/other")), vec![]);
    let listed: Vec<_> = history
        .iter()
        .map(|(at, c)| (*at, c.new.as_str()))
        .collect();
    assert_eq!(listed, vec![(t1(), "Top 8: Mat"), (t0(), "Top 8: Promo")]);
    assert_eq!(tracked.len(), 1);
    assert_eq!(tracked[0].last_changed_at, Some(t1()));
}

#[test]
fn test_regionals_ids_changes_and_last_change() {
    let scratch = Scratch::new();
    let [rid] = seed(&scratch, &[regional()])[..] else {
        panic!("one tournament")
    };
    let moved = Regional {
        date_text: "December 5-6, 2026".to_owned(),
        ..regional()
    };
    committed(&scratch, |work| {
        let stored = ok(work.events().stored_regionals(&moved.page_url));
        let diff = diff_regionals(&stored, std::slice::from_ref(&moved));
        assert_eq!(
            ok(work.events().apply_regional_diff(&diff, t1())),
            Vec::<i64>::new()
        );
    });
    let mut work = scratch.work();
    let tracked = ok(work.events().regionals());
    let history = ok(work.events().changes(rid));
    assert_eq!(ok(work.events().last_change(rid, "date_text")), Some(t1()));
    assert_eq!(ok(work.events().last_change(rid, "venue")), None);
    assert_eq!(tracked.len(), 1);
    assert!(
        tracked[0].regional.date_text == "December 5-6, 2026"
            && tracked[0].last_changed_at == Some(t1())
    );
    let listed: Vec<_> = history
        .iter()
        .map(|(at, c)| (*at, c.field.as_str(), c.old.as_str(), c.new.as_str()))
        .collect();
    let expected = (
        t1(),
        "date_text",
        "November 28-29, 2026",
        "December 5-6, 2026",
    );
    assert_eq!(listed, vec![expected]);
}

#[test]
fn test_regional_removed_then_restored() {
    let scratch = Scratch::new();
    let r = regional();
    seed(&scratch, std::slice::from_ref(&r));
    committed(&scratch, |work| {
        let stored = ok(work.events().stored_regionals(&r.page_url));
        ok(work
            .events()
            .apply_regional_diff(&diff_regionals(&stored, &[]), t1()));
    });
    committed(&scratch, |work| {
        let stored = ok(work.events().stored_regionals(&r.page_url));
        assert!(stored[0].removed);
        let diff = diff_regionals(&stored, std::slice::from_ref(&r));
        ok(work.events().apply_regional_diff(&diff, t1()));
    });
    let mut work = scratch.work();
    assert_eq!(ok(work.events().regionals())[0].removed_at, None);
}

#[test]
fn test_unit_of_work_rolls_back_on_error() {
    let scratch = Scratch::new();
    {
        let mut work = scratch.work();
        let p = page(REG_URL);
        ok(work.events().apply_page_diff(&diff_pages(&[], &[p]), t0()));
        // The use case fails here: the work is dropped without its commit.
    }
    let mut work = scratch.work();
    assert!(ok(work.events().is_empty()));
}

#[test]
fn unit_a_work_that_only_read_commits_without_a_transaction() {
    let scratch = Scratch::new();
    let mut work = scratch.work();
    assert!(ok(work.events().is_empty()));
    ok(work.commit());
    assert!(ok(scratch.work().events().is_empty()));
}

#[test]
fn unit_a_page_gone_meanwhile_is_missing() {
    let scratch = Scratch::new();
    let gone = Match {
        key: "u/gone".to_owned(),
        value: page("u/gone"),
        changes: vec![],
        restored: false,
    };
    let pages = Diff {
        matched: vec![gone],
        ..Diff::default()
    };
    let error = failing(&scratch, |work| work.events().apply_page_diff(&pages, t0()));
    assert_eq!(error, StoreError::Missing("event page u/gone".to_owned()));
    let removed = Diff::<String, EventPage> {
        removed: vec!["u/gone".to_owned()],
        ..Diff::default()
    };
    let error = failing(&scratch, |work| {
        work.events().apply_page_diff(&removed, t0())
    });
    assert_eq!(error, StoreError::Missing("event page u/gone".to_owned()));
}

#[test]
fn unit_a_tournament_gone_meanwhile_is_missing() {
    let scratch = Scratch::new();
    let tournaments = Diff {
        matched: vec![Match {
            key: 404,
            value: regional(),
            changes: vec![],
            restored: false,
        }],
        ..Diff::default()
    };
    let error = failing(&scratch, |work| {
        work.events().apply_regional_diff(&tournaments, t0())
    });
    assert_eq!(error, StoreError::Missing("tournament 404".to_owned()));
    let removed = Diff::<i64, Regional> {
        removed: vec![404],
        ..Diff::default()
    };
    let error = failing(&scratch, |work| {
        work.events().apply_regional_diff(&removed, t0())
    });
    assert_eq!(error, StoreError::Missing("tournament 404".to_owned()));
}

#[test]
fn unit_the_venues_of_every_stored_tournament() {
    let scratch = Scratch::new();
    let porto = Regional {
        organizer: "B".to_owned(),
        venue: "Porto, Portugal".to_owned(),
        ..regional()
    };
    seed(&scratch, &[regional(), porto]);
    let mut venues = ok(scratch.work().tournament_venues());
    venues.sort();
    assert_eq!(venues, vec!["IFA, Elx, Spain", "Porto, Portugal"]);
}
