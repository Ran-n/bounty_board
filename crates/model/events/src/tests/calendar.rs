/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:20.934125
+ Revised: 	2026/12/23 04:18:07.935309
*/

//! `tests/domain/test_calendar.py`, with the checked-in calendar from the golden (`scripts/goldens/a2.py` at tag
//! `v1.0.0`).

use crate::calendar::{CalendarEntry, CalendarError, build_calendar, escape, fold, uri};
use jiff::Timestamp;
use jiff::civil::date;
use jiff::tz::TimeZone;
use proptest::prelude::*;
use serde_json::Value;

fn stamp() -> Timestamp {
    TimeZone::UTC
        .to_timestamp(date(2026, 10, 4).at(12, 0, 0, 0))
        .unwrap_or_else(|error| panic!("{error}"))
}

fn entry() -> CalendarEntry {
    CalendarEntry {
        uid: "regional-1@bounty_board".to_owned(),
        start: date(2026, 11, 28),
        end: date(2026, 11, 29),
        summary: "Regional - Elx, Spain".to_owned(),
        location: "IFA, N-340, Elx, Spain".to_owned(),
        description: "Organizer: Victory Road\nRegistration: https://x.test".to_owned(),
        url: "https://x.test".to_owned(),
    }
}

fn golden() -> Value {
    serde_json::from_str(include_str!("../../goldens/calendar.json"))
        .unwrap_or_else(|error| panic!("a golden that isn't JSON: {error}"))
}

fn checked_in() -> String {
    golden()["ics"]
        .as_str()
        .unwrap_or_else(|| panic!("no calendar in the golden"))
        .to_owned()
}

#[test]
fn test_all_day_event_with_exclusive_end() {
    let text = calendar(&[entry()]);
    assert!(text.contains("DTSTART;VALUE=DATE:20261128\r\n"));
    assert!(text.contains("DTEND;VALUE=DATE:20261130\r\n"));
    assert!(text.contains("DTSTAMP:20261004T120000Z\r\n"));
    assert!(text.starts_with("BEGIN:VCALENDAR\r\n") && text.ends_with("END:VCALENDAR\r\n"));
}

#[test]
fn test_text_values_are_escaped() {
    let text = calendar(&[entry()]);
    assert!(text.contains("LOCATION:IFA\\, N-340\\, Elx\\, Spain"));
    assert!(text.contains("DESCRIPTION:Organizer: Victory Road\\nRegistration: https://x.test"));
}

#[test]
fn test_empty_calendar_is_valid() {
    assert_eq!(calendar(&[]).matches("BEGIN:VEVENT").count(), 0);
}

#[test]
fn test_escape_specials() {
    assert_eq!(escape("a;b,c\\d\ne"), "a\\;b\\,c\\\\d\\ne");
}

#[test]
fn test_fold_keeps_lines_within_75_octets_and_utf8_intact() {
    let line = format!("SUMMARY:{}", "Alfândega ".repeat(20));
    let folded = fold(&line);
    let parts: Vec<&str> = folded.split("\r\n ").collect();
    assert!(parts.iter().all(|part| part.len() <= 75));
    assert_eq!(parts.concat(), line);
}

#[test]
fn test_short_line_unchanged() {
    assert_eq!(fold("VERSION:2.0"), "VERSION:2.0");
}

/// A lone CR passed through raw and ended the content line in the middle of a value.
#[test]
fn regression_every_line_break_style_is_escaped_to_backslash_n() {
    for text in ["a\rb", "a\r\nb", "a\nb"] {
        assert_eq!(escape(text), "a\\nb", "{text:?}");
    }
}

/// UID is a TEXT value (escaped) and URL a URI value, so neither may carry a raw CR or LF into the file.
#[test]
fn regression_uid_is_escaped_and_url_cannot_break_the_line() {
    let bad = CalendarEntry {
        uid: "a,b;c\r\nX:evil".to_owned(),
        url: "https://x.test/a b\r\nX:evil".to_owned(),
        ..entry()
    };
    let text = calendar(&[bad]);
    assert!(text.contains("UID:a\\,b\\;c\\nX:evil\r\n"));
    assert!(text.contains("URL:https://x.test/a%20b%0D%0AX:evil\r\n"));
    assert!(!text.contains("\r\nX:evil"));
}

#[test]
fn test_uri_keeps_a_normal_url_and_encodes_controls_and_spaces() {
    assert_eq!(uri("https://x.test/p?q=1&r=é"), "https://x.test/p?q=1&r=é");
    assert_eq!(uri("a b\tc\x7f"), "a%20b%09c%7F");
}

/// Up to `most` of any characters, control characters included (Hypothesis' `st.text()`).
fn any_text(most: usize) -> impl Strategy<Value = String> {
    proptest::collection::vec(any::<char>(), 0..=most).prop_map(|chars| chars.into_iter().collect())
}

proptest! {
    #[test]
    fn property_escape_never_leaves_a_raw_line_break(
        text in prop_oneof![any_text(200), "[\\r\\n a]{0,20}"]
    ) {
        let escaped = escape(&text);
        prop_assert!(!escaped.contains(['\r', '\n']));
    }

    #[test]
    fn property_a_calendar_of_any_text_has_only_crlf_line_ends_and_no_injected_lines(
        text in prop_oneof![any_text(200), "[\\r\\n :;,a]{0,40}"]
    ) {
        let any = CalendarEntry {
            uid: text.clone(),
            summary: text.clone(),
            location: text.clone(),
            description: text.clone(),
            url: text,
            ..entry()
        };
        let out = calendar(&[any]);
        let unfolded = out.replace("\r\n ", "");
        let lines: Vec<&str> = unfolded.split("\r\n").collect();
        prop_assert_eq!(lines.last().copied(), Some(""));
        prop_assert!(lines.iter().all(|line| !line.contains(['\r', '\n'])));
        let begins = lines[..lines.len() - 1]
            .iter()
            .filter(|line| line.split(':').next().and_then(|name| name.split(';').next()) == Some("BEGIN"))
            .count();
        prop_assert_eq!(begins, 2);
    }
}

/// Fixed entries covering what the file format has to carry: escapes, a folded UTF-8 line, a one-day event.
fn golden_entries() -> [CalendarEntry; 2] {
    [
        entry(),
        CalendarEntry {
            uid: "regional-2@bounty_board".to_owned(),
            start: date(2027, 1, 9),
            end: date(2027, 1, 9),
            summary: "Treasure Cup - Alfândega do Porto; Centro de Congressos, Porto, Portugal (second weekend)"
                .to_owned(),
            location: "Rua Nova da Alfândega, 4050-430 Porto".to_owned(),
            description: String::new(),
            url: "https://x.test/a b".to_owned(),
        },
    ]
}

/// Calendar apps keep what they imported: the file's shape must not drift between versions unnoticed.
#[test]
fn test_the_exported_file_is_the_checked_in_one() {
    assert_eq!(calendar(&golden_entries()), checked_in());
}

#[test]
fn test_the_checked_in_file_is_a_well_formed_calendar() {
    let text = checked_in();
    let lines: Vec<&str> = text.split("\r\n").collect();
    assert_eq!(lines[0], "BEGIN:VCALENDAR");
    assert_eq!(lines[lines.len() - 2..], ["END:VCALENDAR", ""]);
    assert!(lines.iter().all(|line| line.len() <= 75));
    let joined = lines.join("\r\n").replace("\r\n ", "");
    let unfolded: Vec<&str> = joined.split("\r\n").collect();
    let count = |wanted: &str| unfolded.iter().filter(|line| **line == wanted).count();
    assert_eq!((count("BEGIN:VEVENT"), count("END:VEVENT")), (2, 2));
    assert!(unfolded.contains(&"DTSTART;VALUE=DATE:20270109"));
    assert!(unfolded.contains(&"DTEND;VALUE=DATE:20270110"));
    assert!(unfolded.contains(&"URL:https://x.test/a%20b"));
}

#[test]
fn golden_lines_are_folded_and_addresses_written_as_python_does() {
    let all = golden();
    let folds = all["fold"]
        .as_object()
        .unwrap_or_else(|| panic!("no folds"));
    assert!(!folds.is_empty());
    for (line, folded) in folds {
        assert_eq!(Some(fold(line).as_str()), folded.as_str(), "{line:?}");
    }
    let uris = all["uri"]
        .as_object()
        .unwrap_or_else(|| panic!("no addresses"));
    assert!(!uris.is_empty());
    for (text, written) in uris {
        assert_eq!(Some(uri(text).as_str()), written.as_str(), "{text:?}");
    }
}

/// The calendar of `entries`, stamped `stamp()`.
fn calendar(entries: &[CalendarEntry]) -> String {
    build_calendar(entries, stamp()).unwrap_or_else(|error| panic!("{error}"))
}

/// Python's `entry.end + timedelta(days=1)` raises OverflowError for an event ending on the last day a date
/// holds: no calendar is written with a DTEND that isn't after the event.
#[test]
fn unit_an_event_on_the_last_day_a_date_holds_is_an_error() {
    let last = CalendarEntry {
        end: date(9999, 12, 31),
        ..entry()
    };
    let error = CalendarError {
        uid: last.uid.clone(),
        end: date(9999, 12, 31),
    };
    assert_eq!(
        build_calendar(&[entry(), last], stamp()),
        Err(error.clone())
    );
    assert!(
        error.to_string().ends_with(": date value out of range"),
        "{error}"
    );
    let day_before = CalendarEntry {
        end: date(9999, 12, 30),
        ..entry()
    };
    assert!(calendar(&[day_before]).contains("DTEND;VALUE=DATE:99991231\r\n"));
}
