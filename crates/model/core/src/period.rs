/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:00.448992
+ Revised: 	2026/12/20 02:48:22.069613
*/

//! The looser periods event pages give: `January 2027`, `Sep – Oct, 2026`, `August 2026 onwards`,
//! `October 2026 –`, `Starting August 13, 2026`. [`parse_period`] reads them to the day when days are named, else
//! to the month, with an open end when the period runs on ("onwards", "starting", a trailing dash).

use crate::dates::{ZERO_WIDTH_SPACE, calendar_date, compiled, month_number, parse_date_range};
use crate::python::numbers::parse_int;
use crate::text;
use jiff::civil::Date;
use regex::Regex;
use std::sync::LazyLock;

static MONTH_OR_YEAR: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"\b([A-Za-z]{3,9})\b\.?|\b(\d{4})\b"));
static OPEN_END: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?i)\b(?:onwards?|starting)\b|[-–—~]\s*$"));

/// When an event page's events run; `end` is `None` when the page gives no end ("onwards").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Period {
    pub start: Date,
    pub end: Option<Date>,
}

impl Period {
    /// Whether the period was over before `today`.
    pub fn has_ended(&self, today: Date) -> bool {
        self.end.is_some_and(|end| end < today)
    }
}

/// The period an event page states, to the day when it names days, else to the month.
pub fn parse_period(text: &str) -> Option<Period> {
    let cleaned = text.replace(ZERO_WIDTH_SPACE, "");
    let cleaned = text::strip(&cleaned);
    let open_end = OPEN_END.is_match(cleaned);
    if let Some(days) = parse_date_range(cleaned) {
        let end = (!open_end).then_some(days.end);
        return Some(Period {
            start: days.start,
            end,
        });
    }
    let months = months(cleaned);
    let ((y1, m1), (y2, m2)) = (*months.first()?, *months.last()?);
    // A year no date can have ("Sep 0000") is as unreadable as any other text.
    let start = calendar_date(y1, m1, 1)?;
    let end = if open_end {
        None
    } else {
        Some(calendar_date(y2, m2, 1)?.last_of_month())
    };
    Some(Period { start, end })
}

/// Each month named, in order, as (year, month). A month without its own year takes the next year named, or the
/// year before it when it comes later in the year than the month after it ("December - January 2027"); with no
/// year after it, the last one before it. No year at all: nothing.
fn months(text: &str) -> Vec<(i64, i8)> {
    let mut named: Vec<(Option<i64>, i8)> = Vec::new();
    let mut last = None;
    for found in MONTH_OR_YEAR.captures_iter(text) {
        // Four digits always make a year.
        if let Some(year) = found.get(2).and_then(|year| parse_int(year.as_str())) {
            last = Some(year);
            with_year(&mut named, year);
        } else if let Some(month) = found.get(1).and_then(|word| month_number(word.as_str())) {
            named.push((None, month));
        }
    }
    let Some(last) = last else {
        return Vec::new();
    };
    named
        .into_iter()
        .map(|(year, month)| (year.unwrap_or(last), month))
        .collect()
}

/// Gives the months at the end of `named` that have no year yet the year they belong to, `year` being the one
/// named after them.
fn with_year(named: &mut [(Option<i64>, i8)], year: i64) {
    let mut following = (year, 13);
    for entry in named.iter_mut().rev() {
        if entry.0.is_some() {
            break;
        }
        let month = entry.1;
        let at = if month > following.1 {
            following.0 - 1
        } else {
            following.0
        };
        *entry = (Some(at), month);
        following = (at, month);
    }
}
