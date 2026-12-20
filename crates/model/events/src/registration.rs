/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:04.702806
+ Revised: 	2026/12/20 01:11:16.429022
*/

//! Registration-opening notes on Regionals pages.
//!
//! Example on the site: `*Registration begins 2nd August 9AM(CEST)`. The note rarely names a year, so it is
//! inferred as the latest year that still puts the opening on or before the event itself.

use bounty_board_core::dates::{DAY_PATTERN, MONTH_PATTERN, calendar_date, month_number};
use bounty_board_core::python::numbers::parse_int;
use bounty_board_core::text;
use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// What starts a note that says when registration opens.
pub const NOTE_PATTERN: &str =
    r"(?i)registration\s+(?:begins|opens|starts|will\s+(?:open|begin|start))";

/// The time zones the notes name, with their offset from UTC in minutes.
pub const TIMEZONE_OFFSETS: [(&str, i64); 27] = [
    ("UTC", 0),
    ("GMT", 0),
    ("WET", 0),
    ("WEST", 60),
    ("BST", 60),
    ("CET", 60),
    ("CEST", 120),
    ("EET", 120),
    ("EEST", 180),
    ("EST", -300),
    ("EDT", -240),
    ("CST", -360),
    ("CDT", -300),
    ("MST", -420),
    ("MDT", -360),
    ("PST", -480),
    ("PDT", -420),
    ("AEST", 600),
    ("AEDT", 660),
    ("ACST", 570),
    ("AWST", 480),
    ("NZST", 720),
    ("NZDT", 780),
    ("JST", 540),
    ("KST", 540),
    ("SGT", 480),
    ("BRT", -180),
];

/// The day and month patterns of the dates on the site (core's), so a note reads days and months as they do.
pub const DAY: &str = DAY_PATTERN;
pub const MONTH: &str = MONTH_PATTERN;

/// A registration-opening alert is still sent this late (the PC was off at the time).
pub const OPENING_GRACE: SignedDuration = SignedDuration::from_hours(12);

static NOTE: LazyLock<Regex> = LazyLock::new(|| compiled(NOTE_PATTERN));
/// "2nd August", "1st of August", "12 July 2026".
pub(crate) static DATE_DAY_FIRST: LazyLock<Regex> =
    LazyLock::new(|| compiled(&format!(r"{DAY}\s+(?:of\s+)?{MONTH}(?:,?\s+(\d{{4}}))?")));
/// "August 2", "Dec 31, 2026".
pub(crate) static DATE_MONTH_FIRST: LazyLock<Regex> =
    LazyLock::new(|| compiled(&format!(r"{MONTH}\s+{DAY}(?:,?\s+(\d{{4}}))?")));
static TIME: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?i)(\d{1,2})(?::(\d{2}))?\s*(am|pm)?"));
static ZONE: LazyLock<Regex> = LazyLock::new(|| compiled(r"\b([A-Z]{2,5})\b"));

fn compiled(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|error| panic!("bad pattern {pattern}: {error}"))
}

/// The first line that announces when registration opens, without its leading markers; `""` when none does.
pub fn find_registration_note(lines: &[impl AsRef<str>]) -> String {
    lines
        .iter()
        .map(AsRef::as_ref)
        .find(|line| NOTE.is_match(line))
        .map(|line| text::strip(line.trim_start_matches(['*', '※', '・', ' '])).to_owned())
        .unwrap_or_default()
}

/// Whether a registration opening at `opens` is to be announced `now`: from `lead` before it until
/// [`OPENING_GRACE`] after it.
pub fn opening_due(opens: Timestamp, lead: SignedDuration, now: Timestamp) -> bool {
    let since = now.duration_since(opens);
    -lead <= since && since <= OPENING_GRACE
}

/// The opening moment, or `None` when the note can't be read. Without a time the opening is taken as 00:00;
/// without a time zone, as UTC.
pub fn parse_registration_opening(
    note: &str,
    event_start: Option<Date>,
    today: Date,
) -> Option<Timestamp> {
    let rest = &note[NOTE.find(note)?.end()..];
    let found = find_date(rest)?;
    // "2nd August 9AM (CEST)", else "9AM CEST on 2 August"
    let (before, after) = (&rest[..found.start], &rest[found.end..]);
    let time = find_time(after)
        .or_else(|| find_time(before))
        .unwrap_or(Time::midnight());
    let offset = find_offset(after)
        .or_else(|| find_offset(before))
        .unwrap_or(0);
    let year = match found.year {
        Some(year) => year,
        None => likely_year(found.month, found.day, event_start, today)?,
    };
    let local = DateTime::from_parts(calendar_date(year, found.month, found.day)?, time);
    let utc = local.checked_sub(SignedDuration::from_mins(offset)).ok()?;
    if !(1..=9999).contains(&utc.year()) {
        return None; // past what a date can hold, as Python's OverflowError
    }
    TimeZone::UTC.to_timestamp(utc).ok()
}

/// The year of a date given without one: the latest that keeps it on or before the event (`None` when that date
/// doesn't exist); with no event date, the one nearest `today` (a note read in November about "1 December" means
/// this December, not last).
fn likely_year(month: i8, day: i64, event_start: Option<Date>, today: Date) -> Option<i64> {
    if let Some(event) = event_start {
        let year = i64::from(event.year());
        let date = calendar_date(year, month, day)?;
        return Some(if date > event { year - 1 } else { year });
    }
    let year = i64::from(today.year());
    let distance = |candidate: i64| {
        calendar_date(candidate, month, day).map(|date| (date - today).get_days().unsigned_abs())
    };
    let nearest = [year - 1, year, year + 1]
        .into_iter()
        .filter_map(|candidate| distance(candidate).map(|days| (days, candidate)))
        .min_by_key(|(days, _)| *days); // the first of equals, as Python's min
    Some(nearest.map_or(year, |(_, candidate)| candidate))
}

/// A date the text names: where it starts and ends, and its parts.
struct Found {
    start: usize,
    end: usize,
    month: i8,
    day: i64,
    year: Option<i64>,
}

/// The first date either way round ("2 August", "August 2") whose month is a month's name.
fn find_date(text: &str) -> Option<Found> {
    let day_first = first_month(&DATE_DAY_FIRST, text, (1, 2));
    let month_first = first_month(&DATE_MONTH_FIRST, text, (2, 1));
    [day_first, month_first]
        .into_iter()
        .flatten()
        .min_by_key(|found| found.start)
}

/// The first match of `pattern` whose month group names a month; `groups` are the day's and the month's.
fn first_month(pattern: &Regex, text: &str, groups: (usize, usize)) -> Option<Found> {
    pattern.captures_iter(text).find_map(|found| {
        let month = month_number(found.get(groups.1)?.as_str())?;
        let whole = found.get(0)?;
        Some(Found {
            start: whole.start(),
            end: whole.end(),
            month,
            day: parse_int(found.get(groups.0)?.as_str())?,
            year: number(&found, 3),
        })
    })
}

fn number(found: &Captures<'_>, group: usize) -> Option<i64> {
    found.get(group).and_then(|m| parse_int(m.as_str()))
}

/// The first time of day the text names ("9AM", "18:30", "9:30 PM"); a bare number isn't one, nor is "25:61".
fn find_time(text: &str) -> Option<Time> {
    TIME.captures_iter(text).find_map(|found| {
        let meridiem = found.get(3).map(|m| m.as_str().to_ascii_lowercase());
        if meridiem.is_none() && found.get(2).is_none() {
            return None; // a bare number isn't a time
        }
        let mut hour = number(&found, 1)?;
        let minute = number(&found, 2).unwrap_or(0);
        match meridiem.as_deref() {
            Some("pm") if hour < 12 => hour += 12,
            Some("am") if hour == 12 => hour = 0,
            _ => {}
        }
        let (hour, minute) = (i8::try_from(hour).ok()?, i8::try_from(minute).ok()?);
        ((0..24).contains(&hour) && (0..60).contains(&minute))
            .then(|| Time::constant(hour, minute, 0, 0))
    })
}

/// The offset in minutes of the first time zone the text names.
fn find_offset(text: &str) -> Option<i64> {
    ZONE.captures_iter(text).find_map(|found| {
        let name = found.get(1)?.as_str();
        TIMEZONE_OFFSETS
            .iter()
            .find(|(zone, _)| *zone == name)
            .map(|(_, minutes)| *minutes)
    })
}
