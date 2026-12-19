/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:55:22.404234
+ Revised: 	2026/12/15 15:55:22.404234
*/

//! The date part of an ISO time, as the C code of `datetime.fromisoformat` reads it.

use super::{byte, digits};
use jiff::civil;

/// Where the date ends (`_find_isoformat_datetime_separator`).
pub(super) fn find_separator(bytes: &[u8]) -> Option<usize> {
    let length = bytes.len();
    if length == 7 {
        return Some(7);
    }
    match (byte(bytes, 4), byte(bytes, 5)) {
        (b'-', b'W') => week_separator(bytes),
        (b'-', _) => Some(10),
        (b'W', _) => {
            let digits = (7..length)
                .find(|at| !bytes[*at].is_ascii_digit())
                .unwrap_or(length);
            Some(match digits {
                0..9 => digits,
                _ if digits % 2 == 0 => 7,
                _ => 8,
            })
        }
        _ => Some(8),
    }
}

/// Where a `YYYY-Www…` date ends.
fn week_separator(bytes: &[u8]) -> Option<usize> {
    let length = bytes.len();
    if length <= 8 || byte(bytes, 8) != b'-' {
        return Some(8);
    }
    if length == 9 {
        return None;
    }
    Some(if length > 10 && byte(bytes, 10).is_ascii_digit() {
        8
    } else {
        10
    })
}

/// The date (`parse_isoformat_date`), read from the start; it may read past the separator, as the C code does.
pub(super) fn parse_date(bytes: &[u8]) -> Option<civil::Date> {
    let (year, mut at) = digits(bytes, 0, 4)?;
    let dashed = byte(bytes, at) == b'-';
    at += usize::from(dashed);
    if byte(bytes, at) == b'W' {
        return parse_week_date(bytes, year, at + 1);
    }
    let (month, mut at) = digits(bytes, at, 2)?;
    if dashed {
        (byte(bytes, at) == b'-').then_some(())?;
        at += 1;
    }
    let (day, _) = digits(bytes, at, 2)?;
    let year = i16::try_from(year)
        .ok()
        .filter(|year| (1..=9999).contains(year))?;
    civil::Date::new(year, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok()
}

/// A week date (`YYYY-Www-D`, `YYYYWwwD`, the day 1 when left out), from the week's digits at `at`.
fn parse_week_date(bytes: &[u8], year: i64, at: usize) -> Option<civil::Date> {
    let dashed = byte(bytes, 4) == b'-';
    let (week, mut at) = digits(bytes, at, 2)?;
    let mut day = 1;
    if at < find_separator(bytes)? {
        if dashed {
            (byte(bytes, at) == b'-').then_some(())?;
            at += 1;
        }
        day = digits(bytes, at, 1)?.0;
    }
    let year = i16::try_from(year)
        .ok()
        .filter(|year| (1..=9999).contains(year))?;
    let weekday = civil::Weekday::from_monday_one_offset(i8::try_from(day).ok()?).ok()?;
    let date = jiff::civil::ISOWeekDate::new(year, i8::try_from(week).ok()?, weekday).ok()?;
    Some(date.date()).filter(|date| (1..=9999).contains(&date.year()))
}
