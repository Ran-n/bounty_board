/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:19.317854
+ Revised: 	2026/12/23 15:00:13.456461
*/

//! `tests/application/test_timed_alerts.py`: reminders before a followed tournament and registration openings,
//! each sent once for its date or note.

use super::world::World;
use crate::Alert;
use crate::alert::AlertKind;
use crate::timed::{ChangeLog, DueAlerts, opening_pending, sent_since_change};
use bounty_board_core::clock::Clock;
use bounty_board_core::diff::diff_regionals;
use bounty_board_core::events::Regional;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::testing::{REG_URL, regional};
use bounty_board_events::ports::Events;
use jiff::{SignedDuration, Timestamp, ToSpan};
use std::sync::Arc;

fn on(date_text: &str) -> Regional {
    Regional {
        date_text: date_text.to_owned(),
        ..regional()
    }
}

fn reminders(world: &World) -> Vec<String> {
    let records = world
        .notifications()
        .into_iter()
        .filter(|n| n.kind == "reminder");
    records.map(|n| n.title).collect()
}

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn test_reminder_inside_window_sent_once() {
    // START is 2026-10-04; an event on 2026-10-10 is 6 days away (default window 14).
    let world = World::new();
    world.check(&[]);
    world.check(&[on("October 10-11, 2026")]);
    let sent = reminders(&world);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains("in 6d"), "{sent:?}");
    assert!(world.timed.due().unwrap().is_empty());
}

#[test]
fn test_first_run_logs_due_reminders_without_sending() {
    let world = World::new();
    world.check(&[on("October 10-11, 2026")]);
    assert_eq!(world.notifier.sent().len(), 1); // only the summary
    assert_eq!(reminders(&world).len(), 1);
    assert!(world.timed.due().unwrap().is_empty());
}

#[test]
fn test_reminder_outside_window_or_unfollowed_region() {
    let world = World::new();
    let far_away = Regional {
        organizer: "TAK".to_owned(),
        region: "Oceania".to_owned(),
        ..on("October 8, 2026")
    };
    world.check(&[on("December 5-6, 2026"), far_away]);
    assert!(world.timed.due().unwrap().is_empty());
    world.update(|s| s.remind_days_before = 90);
    assert_eq!(world.timed.due().unwrap().len(), 1);
}

#[test]
fn test_date_change_rearms_reminder() {
    let world = World::new();
    world.check(&[on("October 10-11, 2026")]);
    world.clock.advance(1.hour());
    let moved = on("October 12-13, 2026");
    let mut work = world.uow.begin().unwrap();
    let stored = work.events().stored_regionals(REG_URL).unwrap();
    work.events()
        .apply_regional_diff(&diff_regionals(&stored, &[moved]), world.clock.now())
        .unwrap();
    work.commit().unwrap();
    world.clock.advance(1.hour());
    let due = world.timed.due().unwrap();
    let [alert] = due.as_slice() else {
        panic!("{due:?}")
    };
    assert_eq!(alert.kind, AlertKind::Reminder);
    assert!(alert.headline.contains("in 8d"), "{}", alert.headline);
}

#[test]
fn test_registration_opening_window() {
    let world = World::new();
    let noted = Regional {
        registration_note: "Registration begins 5th October 9AM(CEST)".to_owned(), // 2026-10-05 07:00 UTC
        ..on("November 28-29, 2026")
    };
    world.check(&[noted]);
    assert!(world.timed.due().unwrap().is_empty());
    world.clock.set(utc("2026-10-05T06:40:00Z")); // within the 30 min lead
    let due = world.timed.due().unwrap();
    let [alert] = due.as_slice() else {
        panic!("{due:?}")
    };
    assert_eq!(alert.kind, AlertKind::RegistrationOpening);
    world.dispatcher.dispatch(due.clone()).unwrap();
    assert!(world.timed.due().unwrap().is_empty());
}

#[test]
fn test_registration_opening_too_late_is_skipped() {
    let world = World::new();
    let noted = Regional {
        registration_note: "Registration begins 5th October 9AM(CEST)".to_owned(),
        ..regional()
    };
    world.check(&[noted]);
    world.clock.set(utc("2026-10-06T08:00:00Z")); // > 12 h after opening
    assert!(world.timed.due().unwrap().is_empty());
}

#[test]
fn test_entered_only_reminds_just_the_tournaments_a_player_is_going_to() {
    let world = World::new();
    world.check(&[]);
    world.update(|s| s.alerts.reminders_entered_only = true);
    let other = Regional {
        organizer: "B".to_owned(),
        ..on("October 9, 2026")
    };
    world.check(&[on("October 10-11, 2026"), other]);
    assert!(world.timed.due().unwrap().is_empty()); // nobody going: no reminders sent or due
    let going = world
        .tournaments()
        .into_iter()
        .find(|t| t.regional.organizer == "B")
        .unwrap()
        .id;
    let player = world.players.add().unwrap();
    world.going(going, &player);
    let due = world.timed.due().unwrap();
    let [alert] = due.as_slice() else {
        panic!("{due:?}")
    };
    assert_eq!(
        (alert.kind, alert.regional_id),
        (AlertKind::Reminder, Some(going))
    );
}

#[test]
fn test_disabled_toggles() {
    let world = World::new();
    world.check(&[on("October 10-11, 2026")]);
    world.update(|s| s.alerts.reminders = false);
    world.check(&[on("October 9-10, 2026")]);
    assert_eq!(reminders(&world).len(), 1); // only the first-run one
}

/// The log's lookups, recording what was asked.
struct AskedLog {
    changed: Option<Timestamp>,
    asked: Vec<(String, i64, Option<Timestamp>)>,
}

impl ChangeLog for AskedLog {
    fn last_change(
        &mut self,
        _owner_id: i64,
        _field: &str,
    ) -> Result<Option<Timestamp>, StoreError> {
        Ok(self.changed)
    }

    fn was_sent(
        &mut self,
        kind: &str,
        owner_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        self.asked.push((kind.to_owned(), owner_id, since));
        Ok(true)
    }
}

#[test]
fn test_sent_since_change_asks_the_log_since_the_field_last_changed() {
    let changed = utc("2026-10-01T00:00:00Z");
    let mut log = AskedLog {
        changed: Some(changed),
        asked: Vec::new(),
    };
    let mut asked_at = |now| {
        let about = (4, "date_text");
        sent_since_change(&mut log, AlertKind::Reminder, about, now).unwrap()
    };
    assert!(asked_at(changed));
    let before = changed - SignedDuration::from_hours(1);
    assert!(asked_at(before), "changed while the clock was ahead");
    let reminder = |since| ("reminder".to_owned(), 4, since);
    assert_eq!(log.asked, [reminder(Some(changed)), reminder(None)]);
}

#[test]
fn test_opening_pending_asks_the_log_only_for_an_opening_that_is_due() {
    let (now, lead) = (utc("2026-10-04T10:00:00Z"), SignedDuration::from_mins(30));
    let asked = std::cell::Cell::new(0);
    let never_sent = || {
        asked.set(asked.get() + 1);
        Ok(false)
    };
    assert!(!opening_pending(None, lead, now, never_sent).unwrap());
    let later = now + SignedDuration::from_hours(2);
    assert!(!opening_pending(Some(later), lead, now, never_sent).unwrap());
    let long_ago = now - SignedDuration::from_hours(48);
    assert!(!opening_pending(Some(long_ago), lead, now, never_sent).unwrap());
    assert_eq!(asked.get(), 0);
    let soon = now + SignedDuration::from_mins(10);
    assert!(opening_pending(Some(soon), lead, now, never_sent).unwrap());
    assert_eq!(asked.get(), 1);
    assert!(!opening_pending(Some(now), lead, now, || Ok(true)).unwrap());
}

/// Clock-driven alerts of another kind.
struct Others(Vec<Alert>);

impl DueAlerts for Others {
    fn due(&self) -> Result<Vec<Alert>, StoreError> {
        Ok(self.0.clone())
    }
}

#[test]
fn unit_other_due_alerts_come_after_the_tournaments() {
    let world = World::new();
    world.check(&[]);
    world.update(|s| s.remind_days_before = 90);
    world.check(&[on("December 5-6, 2026")]);
    let other = crate::text::AlertText::shared().test();
    let timed = crate::timed::TimedAlerts::new(
        world.uow.clone(),
        world.settings.clone(),
        Arc::new(world.clock.clone()),
    )
    .also(vec![Arc::new(Others(vec![other.clone()]))]);
    let due = timed.due().unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0], other);
}

#[test]
fn unit_a_removed_tournament_or_a_note_that_reads_as_no_time_is_not_due() {
    let world = World::new();
    let unreadable = Regional {
        registration_note: "Registration opens soon".to_owned(),
        ..regional()
    };
    world.check(&[unreadable]);
    world.check(&[]); // removed
    world.update(|s| s.remind_days_before = 90);
    assert!(world.timed.due().unwrap().is_empty());
}
