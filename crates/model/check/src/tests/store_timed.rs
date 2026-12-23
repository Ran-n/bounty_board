/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.677621
+ Revised: 	2026/12/19 22:51:09.677621
*/

//! The store events' clock-driven alerts and their place in the site check (Python's
//! `tests/application/test_store_events.py`, second part).

use super::store_events::{at_home, event, first_sync, placed};
use super::support::STORE_DOWN;
use super::world::World;
use bounty_board_alerts::AlertKind;
use bounty_board_core::clock::Clock;
use bounty_board_core::failures::SourceError;
use bounty_board_core::testing::{REG_URL, page, regional};
use bounty_board_stores::testing::{TOWN, in_madrid, store_event};
use jiff::ToSpan;
use jiff::civil::DateTime;
use std::collections::BTreeSet;

fn due_ids(w: &World) -> Vec<Option<i64>> {
    w.stores
        .due_alerts()
        .unwrap()
        .iter()
        .map(|a| a.store_event_id)
        .collect()
}

fn due_kinds(w: &World) -> Vec<AlertKind> {
    w.stores
        .due_alerts()
        .unwrap()
        .iter()
        .map(|a| a.kind)
        .collect()
}

fn remind_a_week_ahead(w: &World) {
    w.update(|s| s.stores.remind_days_before = 7);
}

#[test]
fn test_store_event_types_turned_off_send_no_reminders() {
    let w = at_home();
    remind_a_week_ahead(&w);
    let party = event(2, |e| e.series = "Pirates Party 2026 Vol.3".to_owned());
    first_sync(&w, &[store_event(1), party]);
    w.update(|s| s.stores.alert_kinds = vec!["Pirates Party".to_owned()]);
    assert_eq!(due_ids(&w), [Some(2)]);
}

#[test]
fn test_reminder_is_sent_once_per_start_time() {
    let w = at_home();
    remind_a_week_ahead(&w);
    first_sync(&w, &[store_event(1)]);
    let due = w.stores.due_alerts().unwrap();
    assert_eq!(due.len(), 1);
    assert!(due[0].kind == AlertKind::StoreReminder && due[0].headline.contains("in 6d"));
    w.dispatcher.dispatch(due).unwrap();
    assert!(due_kinds(&w).is_empty());
    w.clock.advance(5.minutes());
    let later = in_madrid(DateTime::constant(2026, 10, 11, 17, 0, 0, 0));
    w.store_source.returns(&[event(1, |e| e.starts_at = later)]);
    w.stores.search().unwrap();
    assert_eq!(due_kinds(&w), [AlertKind::StoreReminder]);
}

#[test]
fn test_no_reminder_too_early_or_when_turned_off() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]);
    assert!(
        due_kinds(&w).is_empty(),
        "6 days ahead, default reminder 1 day before"
    );
    w.update(|s| {
        s.stores.remind_days_before = 7;
        s.alerts.reminders = false;
    });
    assert!(due_kinds(&w).is_empty());
}

#[test]
fn test_entered_only_reminds_just_the_events_a_signed_in_player_is_entered_in() {
    let w = at_home();
    w.update(|s| {
        s.stores.remind_days_before = 7;
        s.alerts.reminders_entered_only = true;
    });
    first_sync(&w, &[store_event(1), store_event(2)]);
    assert!(
        due_kinds(&w).is_empty(),
        "nobody signed in: no entries known"
    );
    w.tcg_plus.with(|s| {
        s.entries.insert("bnid-1".to_owned(), BTreeSet::from([2]));
    });
    let player = w.players.add().unwrap().id.unwrap();
    w.entries.sign_in_with_token(player, "token-1").unwrap();
    assert_eq!(due_ids(&w), [Some(2)]);
}

#[test]
fn test_registration_opening_alert_inside_its_window_only() {
    let w = at_home();
    let opens = w.clock.now() + 20.minutes();
    first_sync(&w, &[event(1, |e| e.registration_opens_at = Some(opens))]);
    let due = w.stores.due_alerts().unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].kind, AlertKind::StoreRegistrationOpening);
    w.dispatcher.dispatch(due).unwrap();
    assert!(due_kinds(&w).is_empty());
    w.clock.advance(13.hours());
    assert!(due_kinds(&w).is_empty());
}

#[test]
fn test_no_timed_alerts_for_cancelled_removed_far_or_disabled() {
    let w = at_home();
    remind_a_week_ahead(&w);
    let cancelled = event(1, |e| e.cancelled = true);
    first_sync(
        &w,
        &[cancelled.clone(), store_event(2), placed(3, 30, TOWN)],
    );
    w.store_source.returns(&[cancelled, placed(3, 30, TOWN)]);
    w.stores.search().unwrap();
    assert!(due_kinds(&w).is_empty());
    w.update(|s| s.stores.favourite_stores = vec![30]);
    assert_eq!(due_ids(&w), [Some(3)]);
    w.update(|s| s.stores.enabled = false);
    assert!(due_kinds(&w).is_empty());
}

#[test]
fn test_site_check_sends_store_alerts_with_the_rest_and_counts_them() {
    let w = at_home();
    w.site.pages(&[page(REG_URL)]);
    w.site.regionals(REG_URL, &[regional()]);
    w.store_source.returns(&[store_event(1)]);
    w.run_check(); // first run: summary only
    w.store_source.returns(&[store_event(1), store_event(2)]);
    let report = w.run_check();
    assert_eq!(report.outcome.store_events_found, 2);
    let last = w.notifier.sent().pop().unwrap();
    assert!(
        last.headlines
            .iter()
            .any(|h| h.starts_with("NEW STORE EVENT")),
        "{last:?}"
    );
}

#[test]
fn test_store_alerts_still_go_out_when_the_official_site_is_down() {
    let w = at_home();
    w.site.pages(&[page(REG_URL)]);
    w.run_check();
    w.store_source.returns(&[store_event(1)]);
    w.run_check(); // store baseline
    w.store_source.returns(&[store_event(1), store_event(2)]);
    w.site
        .pages_fail(SourceError::Unreachable("site down".to_owned()));
    let report = w.run_check();
    assert!(!report.outcome.ok && report.outcome.store_events_found == 2);
    let last = w.notifier.sent().pop().unwrap();
    assert!(last.headlines[0].starts_with("NEW STORE EVENT"), "{last:?}");
}

#[test]
fn test_store_search_problem_is_noted_on_a_good_run() {
    let w = at_home();
    w.site.pages(&[page(REG_URL)]);
    w.store_source
        .fails(SourceError::Unreachable("403".to_owned()));
    let report = w.run_check();
    assert!(
        report.outcome.ok && report.outcome.error.contains(STORE_DOWN),
        "{report:?}"
    );
}

#[test]
fn test_timed_alerts_include_store_reminders() {
    let w = at_home();
    remind_a_week_ahead(&w);
    first_sync(&w, &[store_event(1)]);
    let kinds: Vec<AlertKind> = w.timed.due().unwrap().iter().map(|a| a.kind).collect();
    assert_eq!(kinds, [AlertKind::StoreReminder]);
}

#[test]
fn test_store_alerts_found_before_the_first_good_site_check_are_not_lost() {
    let w = at_home();
    w.site
        .pages_fail(SourceError::Unreachable("site down".to_owned()));
    w.store_source.returns(&[store_event(1)]);
    w.run_check(); // site never read yet; store baseline
    w.site.pages(&[page(REG_URL)]);
    w.store_source.returns(&[store_event(1), store_event(2)]);
    let report = w.run_check();
    assert!(report.first_run && report.outcome.alerts == 2, "{report:?}");
    let headlines: Vec<String> = w
        .notifier
        .sent()
        .into_iter()
        .map(|m| m.headlines[0].clone())
        .collect();
    let n = headlines.len();
    assert!(
        headlines[n - 2].starts_with("NEW STORE EVENT"),
        "{headlines:?}"
    );
    assert!(headlines[n - 1].starts_with("Watching"), "{headlines:?}");
}

#[test]
fn unit_an_entry_book_answers_from_the_store_entries() {
    let w = World::new();
    let book: &dyn crate::store_events::EntryBook = w.entries.as_ref();
    assert!(!book.entered_by_anyone(5));
}
