/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 10:57:28.061172
+ Revised: 	2026/12/20 12:19:47.376723
*/

//! What the header says: the rules of `tests/ui/test_views.py` and `tests/ui/test_app.py` that word it. How it is
//! drawn is tested in `ui/workspace`.

use super::support::STORE_DOWN;
use super::world::World;
use crate::header::{Activity, CheckLog, Reading, Tone, status};
use bounty_board_core::failures::SourceError;
use bounty_board_core::store::{RunOutcome, RunRecord};
use bounty_board_core::words::Words;
use bounty_board_i18n::Translator;
use bounty_board_stores::testing::home;
use jiff::{Timestamp, ToSpan, tz::TimeZone};

fn now() -> Timestamp {
    "2026-10-04T12:00:00Z".parse().expect("a moment")
}

fn log(outcome: Option<RunOutcome>) -> CheckLog {
    let run = outcome.map(|outcome| RunRecord {
        id: 1,
        started_at: now() - 5.minutes(),
        finished_at: Some(now()),
        outcome: Some(outcome),
    });
    CheckLog {
        last_run: run,
        unread: 0,
        now: now(),
    }
}

fn said(activity: &Activity, log: Option<&CheckLog>) -> (String, Tone) {
    let translator = Translator::bundled();
    translator.choose("en");
    status(activity, log, &Words::new(&translator, TimeZone::UTC))
}

fn idle(log: &CheckLog) -> (String, Tone) {
    said(&Activity::default(), Some(log))
}

#[test]
fn unit_what_is_being_read_is_said_before_anything_else() {
    let cases = [
        (Reading::Everything, "Checking for events…"),
        (Reading::Products, "Reading the product list…"),
        (Reading::Stores, "Searching TCG+…"),
    ];
    for (reading, text) in cases {
        let activity = Activity {
            reading,
            last_error: "down".to_owned(),
        };
        let (said, tone) = said(&activity, Some(&log(None)));
        assert_eq!((said.as_str(), tone), (text, Tone::Quiet));
        assert!(activity.busy());
        assert_eq!(activity.may_check(), reading != Reading::Everything);
    }
}

#[test]
fn unit_a_background_error_is_said_as_something_wrong() {
    let activity = Activity {
        reading: Reading::Nothing,
        last_error: "Couldn't reach TCG+.".to_owned(),
    };
    let (said, tone) = said(&activity, Some(&log(None)));
    assert_eq!(said, "Background error: Couldn't reach TCG+.");
    assert_eq!(tone, Tone::Wrong);
    assert!(!activity.busy() && activity.may_check());
}

#[test]
fn unit_nothing_is_said_until_the_log_is_read_then_that_no_check_ran() {
    assert_eq!(
        said(&Activity::default(), None),
        (String::new(), Tone::Quiet)
    );
    let (text, tone) = idle(&log(None));
    assert_eq!((text.as_str(), tone), ("Not checked yet", Tone::Quiet));
    let mut under_way = log(Some(RunOutcome::ok()));
    under_way.last_run.as_mut().expect("a run").outcome = None;
    assert_eq!(idle(&under_way).0, "Not checked yet");
}

#[test]
fn unit_a_failed_check_says_when_and_why_cut_at_a_word() {
    let failed = |error: String| RunOutcome {
        ok: false,
        error,
        ..RunOutcome::ok()
    };
    let (text, tone) = idle(&log(Some(failed("down".to_owned()))));
    assert_eq!(text, "Last check failed 5 min ago: down");
    assert_eq!(tone, Tone::Wrong);
    let long = idle(&log(Some(failed("word ".repeat(60)))));
    assert!(long.0.ends_with("word…") && long.0.chars().count() < 160);
}

#[test]
fn unit_a_check_that_went_well_counts_what_it_found() {
    let outcome = RunOutcome {
        pages_found: 2,
        regionals_found: 1,
        ..RunOutcome::ok()
    };
    let (text, tone) = idle(&log(Some(outcome.clone())));
    assert_eq!(text, "Checked 5 min ago · 2 events · 1 tournament");
    assert_eq!(tone, Tone::Quiet);
    let partly = RunOutcome {
        store_events_found: 4,
        error: "one page".to_owned(),
        ..outcome
    };
    let (text, tone) = idle(&log(Some(partly)));
    assert!(text.ends_with("1 tournament · 4 store events · some pages failed"));
    assert_eq!(tone, Tone::Notice);
}

/// Several can be under way at once: a full check is shown over the product list, and that over the stores.
#[test]
fn unit_the_activity_is_what_the_scheduler_reads_the_widest_first() {
    let w = World::new();
    let reading = || Activity::of(&w.scheduler).reading;
    assert_eq!(Activity::of(&w.scheduler), Activity::default());
    w.scheduler.trigger_stores_check();
    assert_eq!(reading(), Reading::Stores);
    w.scheduler.state().checking.products = true; // set while it reads, not when it is asked for
    assert_eq!(reading(), Reading::Products);
    w.scheduler.check_now();
    assert_eq!(reading(), Reading::Everything);
}

#[test]
fn unit_the_activity_carries_what_went_wrong() {
    let w = World::new();
    w.update(|settings| settings.home = home());
    w.store_source
        .fails(SourceError::Unreachable("down".to_owned()));
    w.scheduler.run_once().expect("an iteration");
    let after = Activity::of(&w.scheduler);
    assert_eq!(after.reading, Reading::Nothing);
    assert_eq!(after.last_error, w.scheduler.last_error());
    assert!(after.last_error.contains(STORE_DOWN), "{after:?}");
}
