/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.848554
+ Revised: 	2026/12/19 22:51:09.848554
*/

//! Treasure Cups and Extra Grand Battles next to Regionals (Python's `tests/application/test_tournament_types.py`):
//! typed from their page title, filtered on the board, and alerting only when their type is on; and the timed
//! alerts of `tests/application/test_timed_alerts.py` that need a real check, run on this crate's.

use super::board::seed;
use super::support::{dated, on, titled};
use super::world::World;
use crate::board_filters::{RegionalFilter, filter_regionals};
use crate::check_site::CheckReport;
use bounty_board_alerts::AlertKind;
use bounty_board_core::events::Regional;
use bounty_board_core::testing::{REG_URL, page, regional};
use bounty_board_events::testing::prize_pictures;
use bounty_board_players::Going;
use std::collections::{BTreeMap, BTreeSet};

const CUP_URL: &str = "https://example.test/events/treasure-cup-dec-2026.html";

fn run(w: &World, regionals: &[Regional], cups: &[Regional]) -> CheckReport {
    w.site
        .pages(&[page(REG_URL), titled(CUP_URL, "Treasure Cup December 2026")]);
    let listed = if regionals.is_empty() {
        vec![regional()]
    } else {
        regionals.to_vec()
    };
    w.site.regionals(REG_URL, &listed);
    w.site.regionals(CUP_URL, cups);
    w.run_check()
}

fn cup(organizer: &str, date_text: &str, venue: &str) -> Regional {
    Regional {
        organizer: organizer.to_owned(),
        date_text: date_text.to_owned(),
        venue: venue.to_owned(),
        page_url: CUP_URL.to_owned(),
        ..regional()
    }
}

fn shop() -> Regional {
    cup("Shop", "December 12, 2026", "Shop, Porto, Portugal")
}

#[test]
fn test_board_types_each_tournament_from_its_page() {
    let w = World::new();
    run(&w, &[], &[shop()]);
    let views: BTreeMap<String, _> = w
        .board
        .regionals()
        .unwrap()
        .into_iter()
        .map(|v| (v.regional.organizer.clone(), v))
        .collect();
    assert!(
        views["Victory Road"].tournament == "Regional"
            && views["Shop"].tournament == "Treasure Cup"
    );
    let all: Vec<_> = views.values().cloned().collect();
    assert_eq!(w.board.tournament_types(&all), ["Regional", "Treasure Cup"]);
    assert_eq!(views["Shop"].prize_pictures, prize_pictures());
}

#[test]
fn test_filter_by_type_and_search_by_type() {
    let w = World::new();
    run(&w, &[], &[shop()]);
    let (views, today) = (w.board.regionals().unwrap(), w.board.today());
    let cups = RegionalFilter {
        types: BTreeSet::from(["Treasure Cup".to_owned()]),
        ..RegionalFilter::default()
    };
    let only_cups = filter_regionals(&views, &cups, today);
    assert_eq!(only_cups.len(), 1);
    assert_eq!(only_cups[0].regional.organizer, "Shop");
    let searched = RegionalFilter {
        query: "treasure".to_owned(),
        ..RegionalFilter::default()
    };
    let found = filter_regionals(&views, &searched, today);
    assert_eq!(
        found
            .iter()
            .map(|v| v.regional.organizer.as_str())
            .collect::<Vec<_>>(),
        ["Shop"]
    );
    assert_eq!(
        filter_regionals(&views, &RegionalFilter::default(), today).len(),
        2
    );
}

#[test]
fn test_new_treasure_cup_is_quiet_until_its_type_is_switched_on() {
    let w = World::new();
    run(&w, &[], &[]);
    run(&w, &[], &[shop()]);
    assert!(!w.kinds().contains(&"new_regional".to_owned()));
    w.update(|s| s.alerts.tournament_types.push("Treasure Cup".to_owned()));
    run(
        &w,
        &[],
        &[
            shop(),
            cup("Other shop", "December 12, 2026", "Shop, Vigo, Spain"),
        ],
    );
    let message = w.notifier.sent().pop().unwrap();
    assert!(
        message.body.contains("NEW TREASURE CUP") && message.body.contains("Other shop"),
        "{message:?}"
    );
}

#[test]
fn test_reminders_follow_the_type_setting() {
    let w = World::new();
    run(
        &w,
        &[],
        &[cup("Shop", "October 10, 2026", "Shop, Porto, Portugal")],
    );
    // first run logs due reminders; the cup's type is off
    assert!(!w.kinds().contains(&"reminder".to_owned()));
    w.update(|s| s.alerts.tournament_types.push("Treasure Cup".to_owned()));
    let due = w.timed.due().unwrap();
    assert_eq!(due.len(), 1);
    assert!(
        due[0].kind == AlertKind::Reminder && due[0].detail.contains("Treasure Cup - Shop"),
        "{due:?}"
    );
}

#[test]
fn test_first_run_summary_lists_only_types_that_alert() {
    let w = World::new();
    run(&w, &[], &[shop()]);
    let summary = w.notifier.sent()[0].body.clone();
    let before_pages = summary.split("Current event pages").next().unwrap();
    assert!(
        summary.contains("Victory Road") && !before_pages.contains("Shop"),
        "{summary}"
    );
}

// ------------------------------------------------------------------ timed alerts on the real check

fn reminders(w: &World) -> usize {
    w.kinds().iter().filter(|k| *k == "reminder").count()
}

#[test]
fn test_reminder_inside_window_sent_once() {
    // the start is 2026-10-04; an event on 2026-10-10 is 6 days away (default window 14)
    let w = World::new();
    seed(&w, &[]);
    w.site.regionals(REG_URL, &[dated("October 10-11, 2026")]);
    w.run_check();
    let sent: Vec<_> = w
        .notifications()
        .into_iter()
        .filter(|n| n.kind == "reminder")
        .collect();
    assert!(
        sent.len() == 1 && sent[0].title.contains("in 6d"),
        "{sent:?}"
    );
    assert!(w.timed.due().unwrap().is_empty());
}

#[test]
fn test_first_run_logs_due_reminders_without_sending() {
    let w = World::new();
    seed(&w, &[dated("October 10-11, 2026")]);
    assert_eq!(w.notifier.sent().len(), 1, "only the summary");
    assert_eq!(reminders(&w), 1);
    assert!(w.timed.due().unwrap().is_empty());
}

#[test]
fn test_entered_only_reminds_just_the_tournaments_a_player_is_going_to() {
    let w = World::new();
    seed(&w, &[]);
    w.update(|s| s.alerts.reminders_entered_only = true);
    w.site.regionals(
        REG_URL,
        &[dated("October 10-11, 2026"), on("B", "October 9, 2026")],
    );
    w.run_check();
    assert!(
        w.timed.due().unwrap().is_empty(),
        "nobody going: no reminders sent or due"
    );
    let views = w.board.regionals().unwrap();
    let going = views
        .iter()
        .find(|v| v.regional.organizer == "B")
        .unwrap()
        .id;
    let player = w.players.add().unwrap().id.unwrap();
    w.players.set_going(going, player, Going::Yes).unwrap();
    let due = w.timed.due().unwrap();
    assert_eq!(due.len(), 1);
    assert!(due[0].kind == AlertKind::Reminder && due[0].regional_id == Some(going));
}

#[test]
fn test_disabled_toggles() {
    let w = World::new();
    seed(&w, &[dated("October 10-11, 2026")]);
    w.update(|s| s.alerts.reminders = false);
    w.site.regionals(REG_URL, &[dated("October 9-10, 2026")]);
    w.run_check();
    assert_eq!(reminders(&w), 1, "only the first-run one");
}
