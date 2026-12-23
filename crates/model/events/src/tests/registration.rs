/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:29.780628
+ Revised: 	2026/12/15 16:23:24.289521
*/

//! `tests/domain/test_registration.py` and the registration case of `tests/domain/test_dates.py`.

use crate::registration::{
    DATE_DAY_FIRST, DATE_MONTH_FIRST, DAY, MONTH, OPENING_GRACE, find_registration_note,
    opening_due, parse_registration_opening,
};
use bounty_board_core::dates::{DAY_PATTERN, MONTH_PATTERN};
use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use proptest::prelude::*;

const TODAY: Date = date(2026, 7, 1);
const EVENT: Date = date(2026, 9, 5);

fn utc(day: Date, hour: i8, minute: i8) -> Timestamp {
    TimeZone::UTC
        .to_timestamp(day.at(hour, minute, 0, 0))
        .unwrap_or_else(|error| panic!("{day} {hour}:{minute}: {error}"))
}

fn opens(note: &str) -> Option<Timestamp> {
    parse_registration_opening(note, Some(EVENT), TODAY)
}

#[test]
fn test_parses_opening_moment() {
    let cases = [
        (
            "Registration begins 2nd August 9AM(CEST)",
            utc(date(2026, 8, 2), 7, 0),
        ),
        (
            "Registration begins August 2, 9:30 PM BST",
            utc(date(2026, 8, 2), 20, 30),
        ),
        (
            "Registration opens 12 July 2026 18:00 (UTC)",
            utc(date(2026, 7, 12), 18, 0),
        ),
        (
            "Registration will open on 1st of August at 12AM EDT",
            utc(date(2026, 8, 1), 4, 0),
        ),
        ("Registration starts 3 August", utc(date(2026, 8, 3), 0, 0)),
        (
            "Registration begins 20th August 10AM AEST",
            utc(date(2026, 8, 20), 0, 0),
        ),
    ];
    for (note, expected) in cases {
        assert_eq!(opens(note), Some(expected), "{note}");
    }
}

/// Only the text after the date was searched: "9AM CEST on 2 August" opened at midnight UTC. What follows the date
/// still wins when both sides name one.
#[test]
fn regression_a_time_or_zone_written_before_the_date_counts_too() {
    let cases = [
        (
            "Registration opens at 9AM CEST on 2 August 2026",
            utc(date(2026, 8, 2), 7, 0),
        ),
        (
            "Registration opens at 18:30 (BST), August 2",
            utc(date(2026, 8, 2), 17, 30),
        ),
        (
            "Registration opens 9AM on 2 August (CEST)",
            utc(date(2026, 8, 2), 7, 0),
        ),
        (
            "Registration opens 2 August 9AM, not 8PM JST as said before",
            utc(date(2026, 8, 2), 0, 0),
        ),
    ];
    for (note, expected) in cases {
        assert_eq!(opens(note), Some(expected), "{note}");
    }
}

#[test]
fn test_year_inferred_before_event_crosses_new_year() {
    // Event in January 2027; "December" must mean December 2026.
    let found = parse_registration_opening(
        "Registration begins 1st December",
        Some(date(2027, 1, 15)),
        TODAY,
    );
    assert_eq!(found, Some(utc(date(2026, 12, 1), 0, 0)));
}

#[test]
fn test_without_event_date_uses_today_as_reference() {
    let found = parse_registration_opening("Registration begins 2nd June", None, TODAY);
    assert_eq!(found, Some(utc(date(2026, 6, 2), 0, 0)));
}

#[test]
fn test_unreadable_notes_give_none() {
    let notes = [
        "",
        "Players will receive a Tournament Pass",
        "Registration begins soon",
        "Registration begins 31 June",
    ];
    for note in notes {
        assert_eq!(opens(note), None, "{note}");
    }
}

#[test]
fn test_find_note_strips_markers_and_returns_first_match() {
    let lines = [
        "Date: September 5-6, 2026",
        "*Registration begins 2nd August 9AM(CEST)",
        "*Registration opens later",
    ];
    assert_eq!(
        find_registration_note(&lines),
        "Registration begins 2nd August 9AM(CEST)"
    );
}

#[test]
fn test_find_note_none() {
    assert_eq!(find_registration_note(&["Venue: Utrecht"]), "");
}

proptest! {
    #[test]
    fn property_never_raises(chars in proptest::collection::vec(any::<char>(), 0..=80)) {
        // any 80 characters, control characters included (Hypothesis' `st.text(max_size=80)`)
        let note: String = chars.into_iter().collect();
        let found = parse_registration_opening(&format!("Registration begins {note}"), Some(EVENT), TODAY);
        // A timestamp is always UTC; it is also within the years a Python datetime holds.
        if let Some(moment) = found {
            prop_assert!((1..=9999).contains(&TimeZone::UTC.to_datetime(moment).year()));
        }
    }
}

/// Read in November with no event date, "1 December" was taken as last December, so it never alerted.
#[test]
fn regression_a_coming_opening_without_a_year_or_event_date_is_this_year() {
    let found =
        parse_registration_opening("Registration begins 1 December", None, date(2026, 11, 2));
    assert_eq!(found, Some(utc(date(2026, 12, 1), 0, 0)));
}

#[test]
fn test_an_opening_without_a_year_or_event_date_is_the_one_nearest_today() {
    let january =
        parse_registration_opening("Registration begins 3 January", None, date(2026, 12, 20));
    assert_eq!(january, Some(utc(date(2027, 1, 3), 0, 0)));
    let december =
        parse_registration_opening("Registration begins 20 December", None, date(2027, 1, 3));
    assert_eq!(december, Some(utc(date(2026, 12, 20), 0, 0)));
}

#[test]
fn test_a_29_february_without_a_year_or_event_date_lands_on_a_leap_year() {
    let found =
        parse_registration_opening("Registration begins 29 February", None, date(2027, 11, 2));
    assert_eq!(found, Some(utc(date(2028, 2, 29), 0, 0)));
}

#[test]
fn test_an_opening_is_due_from_the_lead_until_the_grace_runs_out() {
    let at = utc(date(2026, 8, 1), 10, 0);
    let lead = SignedDuration::from_mins(30);
    let moment = |offset: SignedDuration| {
        at.checked_add(offset)
            .unwrap_or_else(|error| panic!("{error}"))
    };
    let cases = [
        (moment(SignedDuration::from_mins(-31)), false),
        (moment(SignedDuration::from_mins(-30)), true),
        (at, true),
        (moment(OPENING_GRACE), true),
        (moment(OPENING_GRACE + SignedDuration::from_secs(1)), false),
    ];
    for (now, due) in cases {
        assert_eq!(opening_due(at, lead, now), due, "{now}");
    }
}

#[test]
fn test_words_and_numbers_that_look_like_dates_and_times_are_skipped() {
    let cases = [
        // "5 players" is not a date
        (
            "Registration begins 5 players, 10 August",
            utc(date(2026, 8, 10), 0, 0),
        ),
        // a bare number is not a time
        (
            "Registration begins 2 August for 16 players at 9AM",
            utc(date(2026, 8, 2), 9, 0),
        ),
        // an impossible time is skipped
        (
            "Registration begins 2 August 25:61 or 10:30",
            utc(date(2026, 8, 2), 10, 30),
        ),
    ];
    for (note, expected) in cases {
        assert_eq!(opens(note), Some(expected), "{note}");
    }
}

/// Registration reads its days and months with the patterns of the site's dates (core's), not copies of them.
#[test]
fn test_registration_shares_the_day_and_month_patterns_of_dates() {
    assert_eq!((DAY, MONTH), (DAY_PATTERN, MONTH_PATTERN));
    assert_eq!(
        DATE_DAY_FIRST.as_str(),
        format!(r"{DAY_PATTERN}\s+(?:of\s+)?{MONTH_PATTERN}(?:,?\s+(\d{{4}}))?")
    );
    assert_eq!(
        DATE_MONTH_FIRST.as_str(),
        format!(r"{MONTH_PATTERN}\s+{DAY_PATTERN}(?:,?\s+(\d{{4}}))?")
    );
}

#[test]
fn unit_dates_and_moments_past_what_a_date_holds_are_unreadable() {
    let early = parse_registration_opening("Registration opens 1 Jan 0001 1AM CEST", None, TODAY);
    assert_eq!(early, None, "before year 1 once in UTC");
    let late = parse_registration_opening("Registration opens 31 Dec 9999 11PM PST", None, TODAY);
    assert_eq!(late, None, "after 9999 once in UTC");
    let leap =
        parse_registration_opening("Registration opens 29 Feb", Some(date(2027, 3, 1)), TODAY);
    assert_eq!(leap, None, "no 29 February in the event's year");
    let impossible = parse_registration_opening("Registration opens 31 June", None, TODAY);
    assert_eq!(impossible, None);
}
