/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:17.191423
+ Revised: 	2026/12/16 04:46:17.191423
*/

//! Times and days in the columns, as SQLAlchemy wrote and read them.

use crate::time::{Unreadable, day_text, instant_text, parse_day, parse_instant};
use jiff::Timestamp;
use jiff::civil::date;
use proptest::prelude::*;

fn moment(text: &str) -> Timestamp {
    text.parse()
        .unwrap_or_else(|error| panic!("{text}: {error}"))
}

#[test]
fn unit_instants_are_written_as_sqlalchemy_wrote_them() {
    assert_eq!(
        instant_text(moment("2026-10-01T12:00:00Z")),
        "2026-10-01 12:00:00.000000"
    );
    assert_eq!(
        instant_text(moment("2026-10-01T09:30:15.123456Z")),
        "2026-10-01 09:30:15.123456"
    );
    // Python's datetimes stop at the microsecond.
    assert_eq!(
        instant_text(moment("2026-10-01T09:30:15.123456789Z")),
        "2026-10-01 09:30:15.123456"
    );
    assert_eq!(
        instant_text(moment("0001-01-01T00:00:00Z")),
        "0001-01-01 00:00:00.000000"
    );
    assert_eq!(day_text(date(2026, 1, 9)), "2026-01-09");
}

#[test]
fn unit_what_fromisoformat_read_is_read() {
    let cases = [
        ("2026-10-01", "2026-10-01T00:00:00Z"),
        ("2026-10-01 10:00:00", "2026-10-01T10:00:00Z"),
        ("2026-10-01T10:00", "2026-10-01T10:00:00Z"),
        ("2026-10-01 10", "2026-10-01T10:00:00Z"),
        ("2026-10-01 10:00:00.5", "2026-10-01T10:00:00.5Z"),
        ("2026-10-01 10:00:00,1234567", "2026-10-01T10:00:00.123456Z"),
        ("2026-10-01 10:00:00.000000+02:00", "2026-10-01T10:00:00Z"),
        ("2026-10-01 10:00:00Z", "2026-10-01T10:00:00Z"),
        ("2026-10-01 10:00:00-05:30:15.5", "2026-10-01T10:00:00Z"),
    ];
    for (text, expected) in cases {
        assert_eq!(parse_instant(text), Ok(moment(expected)), "{text}");
    }
    assert_eq!(parse_day("2026-11-20"), Ok(date(2026, 11, 20)));
}

#[test]
fn unit_what_fromisoformat_refused_is_refused_in_its_words() {
    let refused = [
        "",
        "2026",
        "2026-1-01",
        "2026-13-01",
        "2026-02-30",
        "0000-01-01",
        "2026-10-01 ",
        "2026-10-01 1",
        "2026-10-01 25:00",
        "2026-10-01 10:61",
        "2026-10-01 10:00:00.",
        "2026-10-01 10:00:00+2",
        "2026-10-01 10:00:00+24:00",
        "2026-10-01 10:00:00 junk",
        "２０２６-10-01",
        "-026-10-01",
    ];
    for text in refused {
        assert_eq!(
            parse_instant(text),
            Err(Unreadable(text.to_owned())),
            "{text}"
        );
    }
    assert_eq!(
        parse_day("2026-11-20 00:00"),
        Err(Unreadable("2026-11-20 00:00".to_owned()))
    );
    let error = parse_day("soon").expect_err("not a day");
    assert_eq!(error.to_string(), "Invalid isoformat string: 'soon'");
}

#[test]
fn unit_a_column_that_is_no_text_is_an_error() {
    let connection =
        rusqlite::Connection::open_in_memory().unwrap_or_else(|error| panic!("{error}"));
    let read = connection.query_row("SELECT 5, 'later'", [], |row| {
        row.get::<_, crate::time::Utc>(0)
    });
    assert!(read.is_err());
    let read = connection.query_row("SELECT 'later'", [], |row| {
        row.get::<_, crate::time::Utc>(0)
    });
    assert!(read.is_err());
    let read = connection.query_row("SELECT 'later'", [], |row| {
        row.get::<_, crate::time::Day>(0)
    });
    assert!(read.is_err());
}

proptest! {
    #[test]
    fn property_a_moment_comes_back_to_the_microsecond_and_sorts_as_its_text(
        a in -62_135_596_800_i64..253_402_300_799,
        b in -62_135_596_800_i64..253_402_300_799,
        a_micros in 0..1_000_000_i32,
        b_micros in 0..1_000_000_i32,
    ) {
        let first = Timestamp::new(a, a_micros * 1000).unwrap_or_else(|error| panic!("{error}"));
        let second = Timestamp::new(b, b_micros * 1000).unwrap_or_else(|error| panic!("{error}"));
        prop_assert_eq!(parse_instant(&instant_text(first)), Ok(first));
        prop_assert_eq!(instant_text(first).cmp(&instant_text(second)), first.cmp(&second));
    }

    #[test]
    fn property_a_day_comes_back(year in 1..=9999_i16, month in 1..=12_i8, day in 1..=28_i8) {
        let day = date(year, month, day);
        prop_assert_eq!(parse_day(&day_text(day)), Ok(day));
    }
}
