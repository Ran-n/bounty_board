/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:19.692394
+ Revised: 	2026/12/16 01:05:20.312017
*/

//! `tests/domain/test_alerts.py`: every alert's words.

use crate::alert::{AlertKind, Restored, Timing, Tournament};
use crate::page_alerts::ended_on;
use crate::store_alerts::AutoEntryOutcome;
use crate::text::AlertText;
use bounty_board_core::events::{EventPage, FieldChange, Regional};
use bounty_board_core::period::parse_period;
use bounty_board_core::testing::{REG_URL, page as page_at, regional};
use bounty_board_stores::testing::store_event;
use jiff::Timestamp;
use jiff::civil::{Date, date};
use proptest::prelude::*;

fn text() -> AlertText<'static> {
    AlertText::shared()
}

fn page(title: &str, period: &str) -> EventPage {
    EventPage {
        title: title.to_owned(),
        period: period.to_owned(),
        ..page_at(REG_URL)
    }
}

fn plain_page() -> EventPage {
    page_at(REG_URL)
}

pub(super) fn at(id: i64, r: &Regional) -> Tournament<'_> {
    Tournament::regional(id, r)
}

pub(super) fn changes(list: &[(&str, &str, &str)]) -> Vec<FieldChange> {
    list.iter()
        .map(|(field, old, new)| FieldChange::new(*field, *old, *new))
        .collect()
}

#[test]
fn test_new_regional_headline_uses_city() {
    let r = Regional {
        venue: "Institución Ferial, N-340, Elx, Spain".to_owned(),
        ..regional()
    };
    let a = text().new_regional(&at(4, &r));
    assert_eq!(a.kind, AlertKind::NewRegional);
    assert_eq!(
        a.headline,
        "NEW REGIONAL: November 28-29, 2026 - Elx, Spain"
    );
    assert_eq!(
        (a.regional_id, a.link.as_str()),
        (Some(4), "https://reg.test/1")
    );
    assert!(a.detail.contains("Registration: https://reg.test/1"));
}

#[test]
fn test_change_alert_lists_old_and_new_values() {
    let r = regional();
    let change = changes(&[("date_text", "Nov 1", "Nov 8")]);
    let a = text().regional_changed(&at(1, &r), &change, Restored::No);
    assert_eq!(a.kind, AlertKind::RegionalChanged);
    assert!(a.detail.contains("Date: Nov 1 → Nov 8"), "{}", a.detail);
}

#[test]
fn test_restored_alert_is_labelled() {
    let r = regional();
    let a = text().regional_changed(&at(1, &r), &[], Restored::Yes);
    assert!(a.headline.starts_with("BACK ON THE LIST"));
}

#[test]
fn test_reminder_today_and_later() {
    let r = regional();
    assert!(text().reminder(&at(1, &r), 0).headline.contains("TODAY"));
    assert!(text().reminder(&at(1, &r), 5).headline.contains("in 5d"));
}

#[test]
fn regression_a_tournament_the_next_day_is_said_tomorrow_as_store_events_are() {
    // Tournament reminders said "in 1d" where store event and product reminders said "TOMORROW".
    let r = regional();
    assert!(text().reminder(&at(1, &r), 1).headline.contains("TOMORROW"));
}

#[test]
fn test_registration_opening_mentions_local_time() {
    let r = regional();
    let opens: Timestamp = "2026-08-02T07:00:00Z".parse().unwrap();
    let a = text().registration_opening(&at(1, &r), opens);
    assert_eq!(a.kind, AlertKind::RegistrationOpening);
    assert!(
        a.headline.starts_with("REGISTRATION OPENS"),
        "{}",
        a.headline
    );
}

#[test]
fn test_page_alerts() {
    let p = page("Treasure Cup December 2026", "December 2026 onwards");
    assert_eq!(
        text().event_removed(&p, date(2026, 10, 11)).kind,
        AlertKind::EventRemoved
    );
    let changed = text().event_changed(&p, &changes(&[("title", "A", "B")]));
    assert!(changed.detail.contains("Title: A → B"));
}

const DUBAI: &str =
    "The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates";

#[test]
fn test_new_event_says_where_it_is() {
    let p = page("tabletop.me 2026", "November 6 - 8, 2026");
    let a = text().new_event(&p, Some(&[DUBAI.to_owned()]));
    assert_eq!(a.kind, AlertKind::NewEvent);
    assert_eq!(a.page_url.as_deref(), Some(p.url.as_str()));
    assert!(a.headline.contains("tabletop.me 2026"));
    assert!(
        a.headline.ends_with("Dubai, United Arab Emirates"),
        "{}",
        a.headline
    );
    assert!(
        a.detail.contains(&format!("  {DUBAI}"))
            || a.detail.lines().nth(3).unwrap().contains(DUBAI)
    );
    assert!(a.detail.ends_with(&p.url));
}

#[test]
fn test_new_event_lists_every_location_and_counts_them_in_the_headline() {
    let venues = [
        "5 Woodfield Mall, Schaumburg, IL 60173".to_owned(),
        "3333 Buford Dr, Buford, GA".to_owned(),
    ];
    let a = text().new_event(&plain_page(), Some(&venues));
    let lines: Vec<&str> = a.detail.lines().collect();
    let listed: Vec<String> = venues.iter().map(|v| format!("    {v}")).collect();
    assert_eq!(lines[lines.len() - 3..lines.len() - 1], listed);
    assert_eq!(lines[lines.len() - 1], format!("  {REG_URL}"));
    let bare = text().new_event(&plain_page(), Some(&[])).headline;
    assert!(!a.headline.contains("Schaumburg"));
    assert!(
        a.headline.strip_prefix(&bare).unwrap().contains('2'),
        "{}",
        a.headline
    );
}

#[test]
fn test_new_event_never_leaves_an_unknown_location_out() {
    // A page with no location, or one that couldn't be read, still gets a location line saying so.
    let plain = text().new_event(&plain_page(), Some(&[]));
    let unread = text().new_event(&plain_page(), None);
    assert_eq!(plain.detail.lines().count(), 5);
    assert_eq!(unread.detail.lines().count(), 5);
    assert_ne!(plain.detail, unread.detail);
    assert_eq!(plain.headline, unread.headline);
}

#[test]
fn test_missed_venues_warning_points_at_the_page() {
    let a = text().missed_venues("Finals Season 1", "https://p.test/finals.html", 3);
    assert_eq!(a.kind, AlertKind::SiteWarning);
    assert_eq!(a.page_url.as_deref(), Some("https://p.test/finals.html"));
    assert_eq!(a.link, "https://p.test/finals.html");
    assert!(
        a.detail.contains("https://p.test/finals.html") && a.headline.contains("Finals Season 1")
    );
}

#[test]
fn test_summary_lists_upcoming_or_says_none() {
    let s = text().summary(&[plain_page()], &[(regional(), "Treasure Cup".to_owned())]);
    assert_eq!(s.headline, "Watching 1 event, 1 upcoming tournament");
    assert!(s.detail.contains("IFA, Elx, Spain") && s.detail.contains("Treasure Cup"));
    assert!(
        text()
            .summary(&[], &[])
            .detail
            .contains("(none listed yet)")
    );
}

#[test]
fn test_site_warning_and_test() {
    assert_eq!(text().site_warning("boom").detail, "boom");
    assert_eq!(text().test().kind, AlertKind::Test);
}

const EXTRA_BATTLE: &str = "September 25 - October 11, 2026";

#[test]
fn test_event_gone_after_its_last_day_is_said_ended() {
    for today in [date(2026, 10, 12), date(2026, 10, 13)] {
        let p = page("Extra Grand Battle", EXTRA_BATTLE);
        let a = text().event_removed(&p, today);
        assert_eq!(a.kind, AlertKind::EventRemoved);
        assert_eq!(a.headline, "ENDED: Extra Grand Battle");
        let lines: Vec<&str> = a.detail.lines().collect();
        assert_eq!(lines[0], "EVENT ENDED: Extra Grand Battle");
        assert!(
            lines[1].starts_with("  Why: its dates ended on ")
                && lines[1].contains("Nothing to do")
        );
        assert_eq!(lines[lines.len() - 1], format!("  {}", p.url));
    }
}

#[test]
fn test_event_gone_before_its_end_or_without_one_is_said_removed_with_why() {
    for period in [EXTRA_BATTLE, "December 2026 onwards", ""] {
        let a = text().event_removed(&page("Treasure Cup", period), date(2026, 10, 10));
        assert_eq!(a.headline, "REMOVED: Treasure Cup");
        let lines: Vec<&str> = a.detail.lines().collect();
        assert_eq!(lines[0], "EVENT REMOVED: Treasure Cup");
        assert!(lines[1].starts_with("  Why: ") && lines[1].contains("cancelled"));
    }
}

#[test]
fn regression_event_gone_after_a_period_given_to_the_month_is_said_ended() {
    // Pages naming only months were never seen as ended: reported as removed, behind the removals switch.
    for period in ["Sep - Oct, 2026", "September 2026"] {
        let a = text().event_removed(&page("Treasure Cup", period), date(2026, 11, 2));
        assert_eq!(a.headline, "ENDED: Treasure Cup", "{period}");
    }
}

#[test]
fn test_event_gone_within_the_last_month_of_its_period_is_said_removed() {
    let a = text().event_removed(&page("Treasure Cup", "Sep - Oct, 2026"), date(2026, 10, 30));
    assert_eq!(a.headline, "REMOVED: Treasure Cup");
}

#[test]
fn test_tournament_gone_after_its_dates_is_said_ended() {
    let r = regional();
    let a = text().regional_removed(&at(4, &r), date(2026, 11, 30));
    assert_eq!(a.kind, AlertKind::RegionalRemoved);
    assert!(a.headline.starts_with("REGIONAL ENDED: "));
    assert!(
        a.detail
            .lines()
            .nth(1)
            .unwrap()
            .starts_with("  Why: its dates ended on ")
    );
    assert_eq!(a.regional_id, Some(4));
}

#[test]
fn test_tournament_gone_before_its_dates_is_said_removed_with_why() {
    let r = regional();
    let a = text().regional_removed(&at(4, &r).of_kind("Treasure Cup"), date(2026, 11, 28));
    assert!(
        a.headline.starts_with("TREASURE CUP REMOVED: "),
        "{}",
        a.headline
    );
    assert!(a.detail.lines().nth(1).unwrap().contains("cancelled"));
    assert_eq!(a.link, "https://reg.test/1");
}

#[test]
fn regression_event_on_its_last_day_is_not_ended_and_agrees_with_period_has_ended() {
    // `ended_on` used `end <= today` while `Period.has_ended` used `end < today`: an event on its last day was
    // ended for one and still on for the other.
    let last = date(2026, 10, 11);
    let period = parse_period(EXTRA_BATTLE).unwrap();
    assert!(!period.has_ended(last) && ended_on(EXTRA_BATTLE, last).is_none());
    let removed = text().event_removed(&page("Regionals A", EXTRA_BATTLE), last);
    assert!(removed.headline.starts_with("REMOVED"));
    let day_after = date(2026, 10, 12);
    assert!(period.has_ended(day_after));
    assert_eq!(ended_on(EXTRA_BATTLE, day_after), Some(last));
}

proptest! {
    #[test]
    fn property_ended_on_agrees_with_period_has_ended_on_every_day(days in 0_i64..=14_610) {
        let today: Date = date(2000, 1, 1).checked_add(jiff::Span::new().days(days)).unwrap();
        let period = parse_period(EXTRA_BATTLE).unwrap();
        prop_assert_eq!(ended_on(EXTRA_BATTLE, today).is_some(), period.has_ended(today));
    }
}

#[test]
fn test_gone_events_with_an_impossible_year_do_not_crash_and_are_said_removed() {
    let today = date(2026, 11, 1);
    for dates in ["Sep 0000", "Sep - Oct, 0000", "December - January 0001"] {
        assert!(ended_on(dates, today).is_none(), "{dates}");
        assert!(
            text()
                .event_removed(&page("Regionals A", dates), today)
                .headline
                .starts_with("REMOVED")
        );
        let r = Regional {
            date_text: dates.to_owned(),
            ..regional()
        };
        let gone = text().regional_removed(&at(4, &r), today);
        assert!(
            gone.headline.starts_with("REGIONAL REMOVED"),
            "{}",
            gone.headline
        );
    }
}

#[test]
fn test_an_automatic_entry_alert_lists_each_player_and_says_when_late() {
    let e = store_event(5);
    let lines = [
        "Alba: entered.".to_owned(),
        "Lago: on the waiting list.".to_owned(),
    ];
    let outcome = AutoEntryOutcome {
        lines: &lines,
        player_ids: &[1, 2],
        timing: Timing::OnTime,
    };
    let alert = text().auto_entry(&e, &outcome);
    assert_eq!(alert.kind, AlertKind::AutoEntry);
    assert_eq!(
        (alert.store_event_id, alert.player_ids.as_slice()),
        (Some(5), &[1, 2][..])
    );
    assert!(alert.headline.starts_with("AUTO-ENTRY: Dragon Cards") && alert.link == e.link());
    assert!(
        alert
            .detail
            .ends_with("  Alba: entered.\n  Lago: on the waiting list.")
    );
    assert!(!alert.detail.contains("Late"));
    let late = AutoEntryOutcome {
        lines: &lines[..1],
        player_ids: &[1],
        timing: Timing::Late,
    };
    let late = text().auto_entry(&e, &late);
    assert!(
        late.detail
            .contains("  Late: the app wasn't running when registration opened.\n  Alba: entered.")
    );
}

#[test]
fn unit_every_kind_has_its_stored_name_and_back() {
    assert_eq!(AlertKind::ALL.len(), 22);
    for kind in AlertKind::ALL {
        assert_eq!(AlertKind::from_value(kind.value()), Some(kind));
    }
    assert_eq!(AlertKind::StoreReminder.value(), "store_reminder");
    assert_eq!(AlertKind::from_value("nope"), None);
    assert_eq!(Restored::from(true), Restored::Yes);
    assert_eq!(Restored::from(false), Restored::No);
}

#[test]
fn unit_a_page_change_with_no_changes_keeps_python_s_trailing_line_break() {
    let changed = text().event_changed(&plain_page(), &[]);
    assert!(changed.detail.ends_with(&format!("  {REG_URL}\n")));
    let r = regional();
    let back = text().regional_changed(&at(1, &r), &[], Restored::No);
    assert!(
        back.detail
            .ends_with("Info: https://example.test/events/regional-a.html")
    );
}

#[test]
fn unit_a_tournament_with_a_note_says_it() {
    let r = Regional {
        registration_note: "Registration begins 5th October".to_owned(),
        ..regional()
    };
    let a = text().new_regional(&at(1, &r));
    assert!(a.detail.contains("  Note: Registration begins 5th October"));
}

#[test]
fn unit_a_date_the_language_cant_write_is_shown_plain_and_logged() {
    // a day alone in a style that shows the time of day
    let style = "weekday_date_time";
    let (day, logged) =
        bounty_board_core::log_capture::logs(|| text().date(date(2026, 10, 4), style));
    assert_eq!(day, "2026-10-04");
    assert!(logged.contains(style), "{logged}");
}
