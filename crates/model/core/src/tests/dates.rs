/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:01.822532
+ Revised: 	2026/12/15 13:30:39.918848
*/

//! Ported from `tests/domain/test_dates.py`.

use crate::dates::{DAY_PATTERN, DateRange, MONTH_PATTERN, MONTHS, parse_date_range};
use crate::period::{Period, parse_period};
use jiff::civil::{Date, date};
use proptest::prelude::*;

type Ymd = (i16, i8, i8);

const SITE_FORMATS: [(&str, Ymd, Ymd); 9] = [
    ("November 28-29, 2026", (2026, 11, 28), (2026, 11, 29)),
    ("August 15-16 2026", (2026, 8, 15), (2026, 8, 16)),
    ("September 12, 2026", (2026, 9, 12), (2026, 9, 12)),
    ("Sept 5–6, 2026", (2026, 9, 5), (2026, 9, 6)),
    (
        "November 30 - December 1, 2026",
        (2026, 11, 30),
        (2026, 12, 1),
    ),
    (
        "December 30 - January 2, 2027",
        (2026, 12, 30),
        (2027, 1, 2),
    ),
    ("28-29 November 2026", (2026, 11, 28), (2026, 11, 29)),
    (
        "30 November - 1 December 2026",
        (2026, 11, 30),
        (2026, 12, 1),
    ),
    ("Date: August 1st, 2026", (2026, 8, 1), (2026, 8, 1)),
];

fn day((year, month, day): (i16, i8, i8)) -> Date {
    date(year, month, day)
}

#[test]
fn test_parses_site_formats() {
    for (text, start, end) in SITE_FORMATS {
        let expected = DateRange {
            start: day(start),
            end: day(end),
        };
        assert_eq!(parse_date_range(text), Some(expected), "{text}");
    }
}

#[test]
fn test_unparseable_or_invalid_gives_none() {
    for text in [
        "December 2026 onwards",
        "Sep – Oct, 2026",
        "",
        "TBA",
        "February 30, 2026",
        "Smarch 3, 2026",
        "November 29-28, 2026",
    ] {
        assert_eq!(parse_date_range(text), None, "{text}");
    }
}

#[test]
fn test_days_counts_both_ends() {
    let two = DateRange {
        start: date(2026, 11, 28),
        end: date(2026, 11, 29),
    };
    assert_eq!(two.days(), 2);
    let one = DateRange {
        start: date(2026, 1, 1),
        end: date(2026, 1, 1),
    };
    assert_eq!(one.days(), 1);
}

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn month_name(day: Date) -> &'static str {
    MONTH_NAMES[usize::try_from(day.month() - 1).unwrap_or_default()]
}

/// As Python's `f"{start:%B} {start.day}…"` writes a range.
fn written(start: Date, end: Date) -> String {
    if end.month() != start.month() {
        let (from, to) = (month_name(start), month_name(end));
        format!(
            "{from} {} - {to} {}, {}",
            start.day(),
            end.day(),
            end.year()
        )
    } else if start != end {
        format!(
            "{} {}-{}, {}",
            month_name(start),
            start.day(),
            end.day(),
            start.year()
        )
    } else {
        format!("{} {}, {}", month_name(start), start.day(), start.year())
    }
}

/// Days from the first start tried (2000-01-01) to the last (2099-12-01), as Python's `st.dates` bounds.
fn last_start_offset() -> i32 {
    let span = date(2000, 1, 1)
        .until(date(2099, 12, 1))
        .unwrap_or_else(|error| panic!("two valid dates: {error}"));
    span.get_days()
}

/// Any text of up to `most` characters, every code point included (newlines too), as Python's `st.text`.
fn any_text(most: usize) -> impl Strategy<Value = String> {
    proptest::collection::vec(any::<char>(), 0..=most).prop_map(String::from_iter)
}

proptest! {
    #[test]
    fn property_formatted_ranges_round_trip(offset in 0_i32..=last_start_offset(), extra_days in 0_i32..=3) {
        let start = date(2000, 1, 1).checked_add(jiff::Span::new().days(offset)).unwrap_or(date(2000, 1, 1));
        let end = start.checked_add(jiff::Span::new().days(extra_days)).unwrap_or(start);
        prop_assert_eq!(parse_date_range(&written(start, end)), Some(DateRange { start, end }));
    }

    #[test]
    fn property_never_raises_on_arbitrary_text(text in any_text(60)) {
        let result = parse_date_range(&text);
        prop_assert!(result.is_none_or(|r| r.start <= r.end));
    }

    #[test]
    fn property_parse_period_never_raises_and_never_ends_before_it_starts(text in any_text(60)) {
        let result = parse_period(&text);
        prop_assert!(result.is_none_or(|p| p.end.is_none_or(|end| p.start <= end)));
    }

    #[test]
    fn property_parse_period_of_month_and_any_four_digit_year_never_raises(
        month in proptest::sample::select(MONTHS.map(|(name, _)| name).to_vec()),
        year in 0_u32..=9999,
    ) {
        let result = parse_period(&format!("{month} {year:04}"));
        prop_assert_eq!(result.is_none(), year == 0);
    }
}

type Expected = (&'static str, Ymd, Option<Ymd>);

const EVENT_PAGE_PERIODS: [Expected; 12] = [
    (
        "January 15-17, 2027\u{200b}",
        (2027, 1, 15),
        Some((2027, 1, 17)),
    ),
    (
        "October 1 – December 31, 2026",
        (2026, 10, 1),
        Some((2026, 12, 31)),
    ),
    ("Starting August 13, 2026", (2026, 8, 13), None),
    ("January 2027", (2027, 1, 1), Some((2027, 1, 31))),
    ("August - September 2026", (2026, 8, 1), Some((2026, 9, 30))),
    ("August-September 2026", (2026, 8, 1), Some((2026, 9, 30))),
    ("Sep – Oct, 2026", (2026, 9, 1), Some((2026, 10, 31))),
    ("March 2026 – March 2027", (2026, 3, 1), Some((2027, 3, 31))),
    (
        "December - January 2027",
        (2026, 12, 1),
        Some((2027, 1, 31)),
    ),
    ("February 2028", (2028, 2, 1), Some((2028, 2, 29))),
    ("August 2026 onwards", (2026, 8, 1), None),
    ("October 2026 –", (2026, 10, 1), None),
];

fn check_periods(cases: &[Expected]) {
    for (text, start, end) in cases {
        let expected = Period {
            start: day(*start),
            end: end.map(day),
        };
        assert_eq!(parse_period(text), Some(expected), "{text}");
    }
}

#[test]
fn test_parse_period_reads_event_page_periods() {
    check_periods(&EVENT_PAGE_PERIODS);
}

/// A period written year first read as undated, so its page was never reported as ended.
#[test]
fn regression_a_month_with_no_year_after_it_takes_the_last_one_before_it() {
    check_periods(&[
        (
            "2026 September – October",
            (2026, 9, 1),
            Some((2026, 10, 31)),
        ),
        ("2027: January", (2027, 1, 1), Some((2027, 1, 31))),
        ("March 2026 – May", (2026, 3, 1), Some((2026, 5, 31))),
    ]);
}

#[test]
fn test_parse_period_without_a_month_and_year_gives_none() {
    for text in ["", "TBA", "2026", "Event Season 2026", "Every weekend"] {
        assert_eq!(parse_period(text), None, "{text}");
    }
}

#[test]
fn test_period_has_ended_only_after_its_end() {
    let period = Period {
        start: date(2026, 10, 1),
        end: Some(date(2026, 10, 31)),
    };
    assert!(!period.has_ended(date(2026, 10, 31)));
    assert!(period.has_ended(date(2026, 11, 1)));
    let open = Period {
        start: date(2026, 1, 1),
        end: None,
    };
    assert!(!open.has_ended(date(2099, 1, 1)));
}

/// "Sep 0000" raised ValueError out of `dt.date` instead of giving `None` like other unreadable text.
#[test]
fn regression_parse_period_with_a_year_no_date_has_is_unreadable() {
    for text in [
        "Sep 0000",
        "Sep - Oct, 0000",
        "December - January 0001",
        "Sep 0000 onwards",
    ] {
        assert_eq!(parse_period(text), None, "{text}");
    }
}

#[test]
fn unit_a_range_in_year_one_that_starts_the_year_before_is_unreadable() {
    assert_eq!(parse_date_range("December 30 - January 2, 0001"), None);
    assert_eq!(parse_date_range("May 1, 0000"), None);
}

#[test]
fn unit_digits_of_any_script_are_read_as_python_reads_them() {
    let expected = DateRange {
        start: date(2026, 11, 28),
        end: date(2026, 11, 28),
    };
    assert_eq!(parse_date_range("November ２８, ２０２６"), Some(expected));
}

/// Python checks that registration builds its patterns from these two; registration (in `model/events`) imports
/// them from here, so this checks the half that lives here: the patterns are Python's, one capture group each.
#[test]
fn test_registration_shares_the_day_and_month_patterns_of_dates() {
    assert_eq!(DAY_PATTERN, r"(\d{1,2})(?:st|nd|rd|th)?");
    assert_eq!(MONTH_PATTERN, r"([A-Za-z]{3,9})\.?");
    for pattern in [DAY_PATTERN, MONTH_PATTERN] {
        let compiled =
            regex::Regex::new(pattern).unwrap_or_else(|error| panic!("{pattern}: {error}"));
        assert_eq!(
            compiled.captures_len(),
            2,
            "{pattern}: one group of its own"
        );
    }
}
