/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.461121
+ Revised: 	2026/12/15 15:37:02.210821
*/

//! Python 3.12's `datetime.fromisoformat`, step by step as CPython's C code reads the text: a calendar date
//! (`2026-09-18`, `20260918`) or an ISO week date (`2026-W38-5`, `2026W385`), then any one character, then a time
//! (`14`, `14:00`, `1400`, `14:00:00.5`, `,` for the point too) and an offset (`Z`, `+02:00`, `+0200`, `+02`,
//! `+02:00:00.5`). TCG+ writes `2026-09-18T14:00:00+00:00`, but what it writes is read exactly as the Python app
//! read it.

use jiff::Timestamp;
use jiff::civil::{Date, DateTime, ISOWeekDate, Weekday};
use jiff::tz::TimeZone;

/// A date-time read from text: the wall time, and its offset from UTC in microseconds when the text gave one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IsoDateTime {
    pub wall: DateTime,
    pub offset_us: Option<i64>,
}

impl IsoDateTime {
    /// The instant: the wall time at its offset, in UTC when it has none; `None` past jiff's range (Python's
    /// ends a day later, on 9999-12-31).
    pub fn timestamp(&self) -> Option<Timestamp> {
        // the offset comes off the wall time first: a wall time late on 9999-12-31 at a large offset is still
        // within range in UTC
        let offset = jiff::SignedDuration::from_micros(self.offset_us.unwrap_or(0));
        let utc_wall = self.wall.checked_sub(offset).ok()?;
        Some(utc_wall.to_zoned_datetime(TimeZone::UTC).ok()?.timestamp())
    }
}

mod time;

use time::parse_time;

/// The text's bytes, with a NUL past the end as C reads them.
struct Text<'a>(&'a [u8]);

impl Text<'_> {
    fn at(&self, index: usize) -> u8 {
        self.0.get(index).copied().unwrap_or(0)
    }

    fn len(&self) -> usize {
        self.0.len()
    }

    /// Exactly `count` ASCII digits from `at`, as a number.
    fn digits(&self, at: usize, count: usize) -> Option<i64> {
        (at..at + count).try_fold(0, |total, index| {
            let digit = self.at(index);
            digit
                .is_ascii_digit()
                .then(|| total * 10 + i64::from(digit - b'0'))
        })
    }
}

/// What `datetime.fromisoformat(text)` reads; `None` where it raises `ValueError`.
pub fn from_iso_format(text: &str) -> Option<IsoDateTime> {
    if text.chars().count() < 7 {
        return None;
    }
    let bytes = Text(text.as_bytes());
    let separator = separator_at(&bytes)?;
    let date = parse_date(&bytes, separator)?;
    let (clock, offset_us) = if bytes.len() > separator {
        // the separator may be any one character, a multi-byte one in UTF-8 too
        let width = match bytes.at(separator) {
            b if b & 0x80 == 0 => 1,
            b if b & 0xF0 == 0xE0 => 3,
            b if b & 0xF0 == 0xF0 => 4,
            _ => 2,
        };
        parse_time(&Text(bytes.0.get(separator + width..)?))?
    } else {
        ([0; 4], None)
    };
    let [hour, minute, second, micros] = clock;
    let valid = hour < 24 && minute < 60 && second < 60;
    let offset_valid = offset_us.is_none_or(|us| us.abs() < 86_400_000_000);
    if !valid || !offset_valid {
        return None;
    }
    let wall = date.at(
        i8::try_from(hour).ok()?,
        i8::try_from(minute).ok()?,
        i8::try_from(second).ok()?,
        i32::try_from(micros * 1000).ok()?,
    );
    Some(IsoDateTime { wall, offset_us })
}

/// Where the date ends and the separator is (CPython's `_find_isoformat_datetime_separator`).
fn separator_at(text: &Text<'_>) -> Option<usize> {
    let len = text.len();
    if len == 7 {
        return Some(7);
    }
    if text.at(4) == b'-' {
        if text.at(5) != b'W' {
            return Some(10);
        }
        // 7 bytes returned above, and fewer can't hold the 7 characters checked first
        if len > 8 && text.at(8) == b'-' {
            if len == 9 {
                return None;
            }
            return Some(if len > 10 && text.at(10).is_ascii_digit() {
                8
            } else {
                10
            });
        }
        return Some(8);
    }
    if text.at(4) != b'W' {
        return Some(8);
    }
    let mut end = 7;
    while end < len && text.at(end).is_ascii_digit() {
        end += 1;
    }
    Some(if end < 9 {
        end
    } else if end % 2 == 0 {
        7
    } else {
        8
    })
}

/// The date before `end` (CPython's `parse_isoformat_date`), checked as `datetime` checks it.
fn parse_date(text: &Text<'_>, end: usize) -> Option<Date> {
    let year = text.digits(0, 4)?;
    let mut at = 4;
    let separated = text.at(at) == b'-';
    if separated {
        at += 1;
    }
    if text.at(at) == b'W' {
        return week_date(text, (year, at + 1, end));
    }
    let month = text.digits(at, 2)?;
    at += 2;
    if separated {
        if text.at(at) != b'-' {
            return None;
        }
        at += 1;
    }
    let day = text.digits(at, 2)?;
    python_date(year, month, day)
}

/// An ISO week date: the week from `at`, then its day (Monday when the date stops there).
fn week_date(text: &Text<'_>, (year, mut at, end): (i64, usize, usize)) -> Option<Date> {
    let separated = text.at(4) == b'-';
    let week = text.digits(at, 2)?;
    at += 2;
    let day = if at < end {
        // a separated week date ends at 10 only when a '-' is at 8 (`separator_at`): skipped
        at += usize::from(separated);
        text.digits(at, 1)?
    } else {
        1
    };
    let weekday = Weekday::from_monday_one_offset(i8::try_from(day).ok()?).ok()?;
    let year = i16::try_from(year).ok()?;
    let date = ISOWeekDate::new(year, i8::try_from(week).ok()?, weekday)
        .ok()?
        .date();
    (1..=9999).contains(&date.year()).then_some(date)
}

/// A calendar date as Python's `datetime` takes one: years 1 to 9999.
fn python_date(year: i64, month: i64, day: i64) -> Option<Date> {
    if !(1..=9999).contains(&year) {
        return None;
    }
    Date::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(day).ok()?,
    )
    .ok()
}
