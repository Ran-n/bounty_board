/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:17.064018
+ Revised: 	2026/12/23 15:00:22.301861
*/

//! The run log, the geocoding cache and the counts.

use super::{Scratch, committed, failing, later, ok, seed, t0, t1};
use bounty_board_alerts::log::{NewNotification, Notifications};
use bounty_board_core::events::Regional;
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_core::store::{RunOutcome, Runs, Stats, StoreError};
use bounty_board_core::testing::regional;
use bounty_board_players::player::Player;
use bounty_board_players::ports::Players;
use bounty_board_stores::ports::Venues;
use jiff::SignedDuration;
use std::collections::BTreeMap;

/// A run that went well, with what it counted.
fn went_well(counts: [i64; 3]) -> RunOutcome {
    RunOutcome {
        ok: true,
        pages_found: counts[0],
        regionals_found: counts[1],
        alerts: counts[2],
        ..RunOutcome::default()
    }
}

#[test]
fn test_runs() {
    let scratch = Scratch::new();
    let (good, unfinished) = committed(&scratch, |work| {
        let runs = work.runs();
        assert_eq!(ok(runs.last()), None);
        let failed = ok(runs.start(t0()));
        ok(runs.finish(failed, &RunOutcome::failed("down"), t0()));
        let good = ok(runs.start(t1()));
        ok(runs.finish(good, &went_well([21, 37, 2]), t1()));
        let unfinished = ok(runs.start(later(t1(), SignedDuration::from_hours(1))));
        (good, unfinished)
    });
    let mut work = scratch.work();
    let last = ok(work.runs().last()).unwrap_or_else(|| panic!("a run"));
    assert_eq!(last.id, good);
    let successful = ok(work.runs().last_successful()).unwrap_or_else(|| panic!("a good run"));
    assert_eq!(successful.outcome, Some(went_well([21, 37, 2])));
    assert_ne!(last.id, unfinished);
}

/// A run from before the PC's clock was put back stayed the last one, and a check was due at every look.
#[test]
fn regression_the_last_run_is_the_last_one_made_whatever_the_clock_said() {
    let scratch = Scratch::new();
    let newer = committed(&scratch, |work| {
        let runs = work.runs();
        let ahead = ok(runs.start(t1()));
        ok(runs.finish(ahead, &went_well([1, 1, 1]), t1()));
        let newer = ok(runs.start(t0()));
        ok(runs.finish(newer, &went_well([2, 2, 2]), t0()));
        newer
    });
    let mut work = scratch.work();
    assert_eq!(ok(work.runs().last()).map(|run| run.id), Some(newer));
    assert_eq!(
        ok(work.runs().last_successful()).map(|run| run.id),
        Some(newer)
    );
}

#[test]
fn test_run_outcome_keeps_the_store_event_count() {
    let scratch = Scratch::new();
    committed(&scratch, |work| {
        let run = ok(work.runs().start(t0()));
        let counted = RunOutcome {
            store_events_found: 9,
            ..went_well([1, 2, 3])
        };
        ok(work.runs().finish(run, &counted, t1()));
    });
    let last = ok(scratch.work().runs().last()).unwrap_or_else(|| panic!("a run"));
    assert_eq!(last.outcome.map(|o| o.store_events_found), Some(9));
}

#[test]
fn test_a_finished_run_without_a_verdict_has_no_outcome() {
    let scratch = Scratch::new();
    let raw = scratch.raw();
    raw.execute(
        "INSERT INTO check_run (started_at, finished_at, pages_found, regionals_found, alerts, error, \
         store_events_found) VALUES (?1, ?1, 0, 0, 0, '', 0)",
        ["2026-01-01 00:00:00.000000"],
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let run = ok(scratch.work().runs().last()).unwrap_or_else(|| panic!("a run"));
    assert!(run.outcome.is_none() && run.finished_at.is_some());
}

#[test]
fn unit_finishing_a_run_gone_meanwhile_is_missing() {
    let scratch = Scratch::new();
    let error = failing(&scratch, |work| {
        work.runs().finish(404, &RunOutcome::ok(), t0())
    });
    assert_eq!(error, StoreError::Missing("check run 404".to_owned()));
}

fn place(latitude: f64, longitude: f64, country: &str) -> Place {
    Place {
        coordinates: Coordinates::new(latitude, longitude),
        country: country.to_owned(),
    }
}

#[test]
fn test_venue_cache() {
    let scratch = Scratch::new();
    committed(&scratch, |work| {
        ok(work
            .venues()
            .put("IFA, Elx, Spain", Some(&place(38.2, -0.6, "")), t0()));
        ok(work.venues().put("Nowhere", None, t0()));
    });
    committed(&scratch, |work| {
        let expected = BTreeMap::from([
            (
                "IFA, Elx, Spain".to_owned(),
                Some(Coordinates::new(38.2, -0.6)),
            ),
            ("Nowhere".to_owned(), None),
        ]);
        assert_eq!(ok(work.venues().known()), expected);
        ok(work
            .venues()
            .put("Nowhere", Some(&place(1.0, 2.0, "")), t1()));
    });
    let known = ok(scratch.work().venues().known());
    assert_eq!(known["Nowhere"], Some(Coordinates::new(1.0, 2.0)));
}

#[test]
fn test_venue_cache_keeps_the_country_apart_from_never_asked() {
    let scratch = Scratch::new();
    committed(&scratch, |work| {
        ok(work
            .venues()
            .put("Porto, Portugal", Some(&place(41.15, -8.61, "PT")), t0()));
        ok(work
            .venues()
            .put("Somewhere", Some(&place(1.0, 2.0, "")), t0()));
        ok(work.venues().put("Nowhere", None, t0()));
    });
    let countries = ok(scratch.work().venues().countries());
    let expected = BTreeMap::from([
        ("Porto, Portugal".to_owned(), Some("PT".to_owned())),
        ("Somewhere".to_owned(), Some(String::new())),
        ("Nowhere".to_owned(), Some(String::new())),
    ]);
    assert_eq!(countries, expected);
}

#[test]
fn test_stats_count_rows_without_loading_them() {
    let scratch = Scratch::new();
    let a = Regional {
        organizer: "A".to_owned(),
        ..regional()
    };
    let b = Regional {
        organizer: "B".to_owned(),
        date_text: "November 7, 2026".to_owned(),
        ..regional()
    };
    seed(&scratch, &[a, b]);
    let summary = |title: &str| NewNotification {
        kind: "summary".to_owned(),
        title: title.to_owned(),
        body: "body".to_owned(),
        ..NewNotification::default()
    };
    committed(&scratch, |work| {
        let ana = Player {
            first_name: "Ana".to_owned(),
            ..Player::default()
        };
        ok(work.players().save(&ana));
        ok(work.notifications().add(&summary("Hi"), t0()));
        ok(work.notifications().add(&summary("Old"), t0()));
    });
    committed(&scratch, |work| {
        ok(work.notifications().mark_all_read(t1()));
        ok(work.notifications().add(&summary("New"), t1()));
    });
    let counts = ok(scratch.work().stats().counts());
    let shown = (
        counts.tournaments,
        counts.store_events,
        counts.products,
        counts.players,
    );
    assert_eq!(shown, (2, 0, 0, 1));
    assert_eq!(counts.unread_alerts, 1); // the two read ones don't count
}
