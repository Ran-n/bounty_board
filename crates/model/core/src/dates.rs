/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:56:59.233895
+ Revised: 	2026/12/20 02:48:21.999693
*/

//! The free-text dates the official site uses, read into date ranges.
//!
//! Seen in the wild: `November 28-29, 2026`, `August 15-16 2026` (no comma), `September 12, 2026`. Cross-month
//! ranges (`November 30 - December 1, 2026`) and day-first forms (`28-29 November 2026`) are accepted too.
//! Anything else (`December 2026 onwards`) yields `None`: the caller shows the raw text.
//!
//! Event pages give looser periods: [`crate::period`] reads those.

use crate::python::numbers::parse_int;
use jiff::civil::Date;
use regex::Regex;
use std::sync::LazyLock;

/// Month names and their abbreviations, lower case, with the month's number.
pub const MONTHS: [(&str, i8); 24] = [
    ("january", 1),
    ("jan", 1),
    ("february", 2),
    ("feb", 2),
    ("march", 3),
    ("mar", 3),
    ("april", 4),
    ("apr", 4),
    ("may", 5),
    ("june", 6),
    ("jun", 6),
    ("july", 7),
    ("jul", 7),
    ("august", 8),
    ("aug", 8),
    ("september", 9),
    ("sep", 9),
    ("sept", 9),
    ("october", 10),
    ("oct", 10),
    ("november", 11),
    ("nov", 11),
    ("december", 12),
    ("dec", 12),
];

/// Regex source for a day ("2nd"), one capture group; shared with the registration notes.
pub const DAY_PATTERN: &str = r"(\d{1,2})(?:st|nd|rd|th)?";
/// Regex source for a month name ("Sep."), one capture group; shared with the registration notes.
pub const MONTH_PATTERN: &str = r"([A-Za-z]{3,9})\.?";
/// The site pads some periods with it ("January 15-17, 2027" + U+200B).
pub const ZERO_WIDTH_SPACE: char = '\u{200B}';

const DASH: &str = r"\s*[-–—~]\s*";

static MONTH_FIRST: LazyLock<Regex> = LazyLock::new(|| {
    compiled(&format!(
        r"{MONTH_PATTERN}\s+{DAY_PATTERN}(?:{DASH}(?:{MONTH_PATTERN}\s+)?{DAY_PATTERN})?,?\s+(\d{{4}})"
    ))
});
static DAY_FIRST: LazyLock<Regex> = LazyLock::new(|| {
    compiled(&format!(
        r"{DAY_PATTERN}(?:\s+{MONTH_PATTERN})?(?:{DASH}{DAY_PATTERN})?\s+{MONTH_PATTERN},?\s+(\d{{4}})"
    ))
});

/// A pattern written in this crate: a typo in it is a bug every test shows at once.
pub(crate) fn compiled(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|error| panic!("bad pattern {pattern}: {error}"))
}

/// The number of a month name or abbreviation, any case ("Sept" → 9).
pub fn month_number(name: &str) -> Option<i8> {
    let name = name.to_ascii_lowercase();
    MONTHS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, number)| *number)
}

/// A calendar date as Python's `datetime.date` takes it: years 1 to 9999 only.
pub fn calendar_date(year: i64, month: i8, day: i64) -> Option<Date> {
    if !(1..=9999).contains(&year) {
        return None;
    }
    Date::new(i16::try_from(year).ok()?, month, i8::try_from(day).ok()?).ok()
}

/// The days an event runs, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DateRange {
    pub start: Date,
    pub end: Date,
}

impl DateRange {
    /// How many days the range covers, counting both ends.
    pub fn days(&self) -> i64 {
        i64::from((self.end - self.start).get_days()) + 1
    }
}

/// The first date or range of days `text` names, or `None` when it names none (or an impossible one).
pub fn parse_date_range(text: &str) -> Option<DateRange> {
    month_first(text).or_else(|| day_first(text))
}

fn month_first(text: &str) -> Option<DateRange> {
    let found = MONTH_FIRST.captures(text)?;
    let group = |at: usize| found.get(at).map(|m| m.as_str());
    let (month1, day1) = (group(1)?, group(2)?);
    let ends = Ends {
        month1,
        day1,
        month2: group(3).unwrap_or(month1),
        day2: group(4).unwrap_or(day1),
    };
    ends.build(group(5)?)
}

fn day_first(text: &str) -> Option<DateRange> {
    let found = DAY_FIRST.captures(text)?;
    let group = |at: usize| found.get(at).map(|m| m.as_str());
    let (day1, month2) = (group(1)?, group(4)?);
    let ends = Ends {
        month1: group(2).unwrap_or(month2),
        day1,
        month2,
        day2: group(3).unwrap_or(day1),
    };
    ends.build(group(5)?)
}

/// The two ends of a range as the text names them.
struct Ends<'a> {
    month1: &'a str,
    day1: &'a str,
    month2: &'a str,
    day2: &'a str,
}

impl Ends<'_> {
    fn build(&self, year: &str) -> Option<DateRange> {
        let year = parse_int(year)?;
        let (m1, m2) = (month_number(self.month1)?, month_number(self.month2)?);
        // A range like "December 30 - January 2, 2027" names only the end year.
        let start_year = if m2 < m1 { year - 1 } else { year };
        let start = calendar_date(start_year, m1, parse_int(self.day1)?)?;
        let end = calendar_date(year, m2, parse_int(self.day2)?)?;
        (end >= start).then_some(DateRange { start, end })
    }
}
