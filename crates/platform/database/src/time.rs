/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:26:01.029005
+ Revised: 	2026/12/16 04:46:17.637268
*/

//! Times and days as the Python app stored them (SQLAlchemy on SQLite): text, `YYYY-MM-DD HH:MM:SS.ffffff` in UTC
//! and `YYYY-MM-DD`. Every comparison the repositories make (`>= since`, `MAX`, `ORDER BY`) is one of text, so the
//! format is written exactly; reading takes what Python's `datetime.fromisoformat` took of it (a day alone, no
//! seconds or no fraction, a `T`, an offset, which Python then dropped and so does this).
//!
//! Python's datetimes hold microseconds: a moment written here loses what it has below one.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};

/// A moment in a time column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Utc(pub Timestamp);

/// A day in a date column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Day(pub Date);

/// The text of a time column that `fromisoformat` would not read, in Python's words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Invalid isoformat string: '{0}'")]
pub(crate) struct Unreadable(pub String);

/// `moment` as stored: its UTC wall time to the microsecond.
pub(crate) fn instant_text(moment: Timestamp) -> String {
    let wall = moment.to_zoned_datetime(TimeZone::UTC).datetime();
    format!(
        "{} {:02}:{:02}:{:02}.{:06}",
        day_text(wall.date()),
        wall.hour(),
        wall.minute(),
        wall.second(),
        wall.subsec_nanosecond() / 1000
    )
}

/// `day` as stored.
pub(crate) fn day_text(day: Date) -> String {
    format!("{:04}-{:02}-{:02}", day.year(), day.month(), day.day())
}

/// The moment a time column's text names, its wall time taken as UTC.
pub(crate) fn parse_instant(text: &str) -> Result<Timestamp, Unreadable> {
    let unreadable = || Unreadable(text.to_owned());
    let (day, rest) = split_day(text).ok_or_else(unreadable)?;
    let wall = match rest.chars().next() {
        None => day.to_datetime(jiff::civil::Time::midnight()),
        Some(separator) => wall_time(day, &rest[separator.len_utf8()..]).ok_or_else(unreadable)?,
    };
    wall.to_zoned_datetime(TimeZone::UTC)
        .map(|zoned: ZonedDateTime| zoned.timestamp())
        .map_err(|_| unreadable())
}

/// The day a date column's text names.
pub(crate) fn parse_day(text: &str) -> Result<Date, Unreadable> {
    match split_day(text) {
        Some((day, "")) => Ok(day),
        _ => Err(Unreadable(text.to_owned())),
    }
}

/// `YYYY-MM-DD` at the start of `text`, and what follows it.
fn split_day(text: &str) -> Option<(Date, &str)> {
    let (year, rest) = digits(text, 4)?;
    let (month, rest) = digits(rest.strip_prefix('-')?, 2)?;
    let (day, rest) = digits(rest.strip_prefix('-')?, 2)?;
    let date = Date::new(
        i16::try_from(year).ok()?,
        month_or_day(month)?,
        month_or_day(day)?,
    )
    .ok()?;
    (year > 0).then_some((date, rest))
}

/// `HH[:MM[:SS[.f…]]]` and an offset Python dropped, on `day`.
fn wall_time(day: Date, text: &str) -> Option<DateTime> {
    let (hour, rest) = digits(text, 2)?;
    let (minute, rest) = optional_part(rest)?;
    let (second, rest) = optional_part(rest)?;
    let (nanos, rest) = fraction(rest)?;
    offset(rest)?;
    let time = jiff::civil::Time::new(
        month_or_day(hour)?,
        month_or_day(minute)?,
        month_or_day(second)?,
        nanos,
    )
    .ok()?;
    Some(day.to_datetime(time))
}

/// `:NN` when there is one (0 when not).
fn optional_part(text: &str) -> Option<(u32, &str)> {
    match text.strip_prefix(':') {
        Some(rest) => digits(rest, 2),
        None => Some((0, text)),
    }
}

/// `.f…` or `,f…` as nanoseconds (digits past the sixth are dropped, as Python does); 0 when there is none.
fn fraction(text: &str) -> Option<(i32, &str)> {
    let Some(rest) = text.strip_prefix(['.', ',']) else {
        return Some((0, text));
    };
    let count = rest.bytes().take_while(u8::is_ascii_digit).count();
    if count == 0 {
        return None;
    }
    let micros: String = rest[..count]
        .chars()
        .chain(std::iter::repeat('0'))
        .take(6)
        .collect();
    let micros: i32 = micros.parse().ok()?;
    Some((micros * 1000, &rest[count..]))
}

/// Nothing, `Z` or `±HH:MM[:SS[.f…]]`.
fn offset(text: &str) -> Option<()> {
    if text.is_empty() || text == "Z" {
        return Some(());
    }
    let (hours, rest) = digits(text.strip_prefix(['+', '-'])?, 2)?;
    let (minutes, rest) = digits(rest.strip_prefix(':')?, 2)?;
    let (seconds, rest) = optional_part(rest)?;
    let (_, rest) = fraction(rest)?;
    (rest.is_empty() && hours < 24 && minutes < 60 && seconds < 60).then_some(())
}

/// Exactly `count` ASCII digits at the start of `text`, and what follows them.
fn digits(text: &str, count: usize) -> Option<(u32, &str)> {
    let head = text.get(..count)?;
    if !head.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((head.parse().ok()?, &text[count..]))
}

fn month_or_day(value: u32) -> Option<i8> {
    i8::try_from(value).ok()
}

impl ToSql for Utc {
    fn to_sql(&self, out: Assign<'_>) -> rusqlite::Result<()> {
        out.assign_transient_text(instant_text(self.0))
    }
}

impl FromSql for Utc {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let text = value.as_str()?;
        parse_instant(text)
            .map(Self)
            .map_err(|error| FromSqlError::Other(Box::new(error)))
    }
}

impl ToSql for Day {
    fn to_sql(&self, out: Assign<'_>) -> rusqlite::Result<()> {
        out.assign_transient_text(day_text(self.0))
    }
}

impl FromSql for Day {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let text = value.as_str()?;
        parse_day(text)
            .map(Self)
            .map_err(|error| FromSqlError::Other(Box::new(error)))
    }
}
