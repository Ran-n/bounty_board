/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:18:51.530457
+ Revised: 	2026/12/15 16:23:24.065479
*/

//! iCalendar (RFC 5545) export of Regionals as all-day events.

use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};

pub const PRODID: &str = "-//bounty_board//events//EN";
const MAX_OCTETS: usize = 75;

/// An event ends on the last day a date can hold, so its (exclusive) DTEND can't be written: Python's
/// `OverflowError` ("date value out of range").
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{uid} ends on {end}: date value out of range")]
pub struct CalendarError {
    pub uid: String,
    pub end: Date,
}

/// One all-day event of the export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarEntry {
    pub uid: String,
    pub start: Date,
    /// The last day (inclusive).
    pub end: Date,
    pub summary: String,
    pub location: String,
    pub description: String,
    pub url: String,
}

/// The calendar file: CRLF line ends, lines folded at 75 octets; a [`CalendarError`] when an event ends on the
/// last day a date can hold.
pub fn build_calendar<'a>(
    entries: impl IntoIterator<Item = &'a CalendarEntry>,
    stamp: Timestamp,
) -> Result<String, CalendarError> {
    let stamp_text = stamp.strftime("%Y%m%dT%H%M%SZ").to_string();
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        format!("PRODID:{PRODID}"),
        "CALSCALE:GREGORIAN".to_owned(),
    ];
    for entry in entries {
        lines.extend(event_lines(entry, &stamp_text)?);
    }
    lines.push("END:VCALENDAR".to_owned());
    Ok(lines.iter().map(|line| fold(line) + "\r\n").collect())
}

fn event_lines(entry: &CalendarEntry, stamp: &str) -> Result<[String; 10], CalendarError> {
    // DTEND is exclusive for all-day events.
    let end = entry.end.checked_add(1.day()).map_err(|_| CalendarError {
        uid: entry.uid.clone(),
        end: entry.end,
    })?;
    Ok([
        "BEGIN:VEVENT".to_owned(),
        format!("UID:{}", escape(&entry.uid)),
        format!("DTSTAMP:{stamp}"),
        format!("DTSTART;VALUE=DATE:{}", entry.start.strftime("%Y%m%d")),
        format!("DTEND;VALUE=DATE:{}", end.strftime("%Y%m%d")),
        format!("SUMMARY:{}", escape(&entry.summary)),
        format!("LOCATION:{}", escape(&entry.location)),
        format!("DESCRIPTION:{}", escape(&entry.description)),
        format!("URL:{}", uri(&entry.url)),
        "END:VEVENT".to_owned(),
    ])
}

/// An RFC 5545 TEXT value: backslash, semicolon and comma escaped, every line break (CRLF, CR, LF) as `\n`.
pub fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace(['\r', '\n'], "\\n")
}

/// A URI value: it has no escaping, so spaces and control characters (a stray CR or LF would end the content
/// line) are percent-encoded.
pub fn uri(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c <= ' ' || c == '\x7f' {
            let mut bytes = [0; 4];
            for byte in c.encode_utf8(&mut bytes).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A content line split into 75-octet chunks without breaking UTF-8 sequences.
pub fn fold(line: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let (mut current, mut size) = (String::new(), 0);
    for c in line.chars() {
        let width = c.len_utf8();
        let limit = if out.is_empty() {
            MAX_OCTETS
        } else {
            MAX_OCTETS - 1
        }; // continuation lines start with a space
        if size + width > limit {
            out.push(std::mem::take(&mut current));
            size = 0;
        }
        current.push(c);
        size += width;
    }
    out.push(current);
    out.join("\r\n ")
}
