/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:55:22.345912
+ Revised: 	2026/12/15 15:55:22.345912
*/

//! Times as Python 3.12's `datetime.fromisoformat` reads them (its C code, byte for byte: `YYYY-MM-DD`,
//! `YYYYMMDD` and ISO week dates, any one character between date and time, `HH[:MM[:SS[.f…]]]` with or without
//! colons, `Z` or an offset of up to `±HH:MM:SS.ffffff`, or none) and as `isoformat` writes them back.

mod clock;
mod date;

use clock::{Time, parse_time};
use date::{find_separator, parse_date};
use jiff::{SignedDuration, Timestamp, civil, tz::TimeZone};
use std::fmt::Write;

/// The longest offset Python takes, exclusive, in microseconds (a day).
const DAY_MICROS: i64 = 86_400_000_000;

/// A time as Python holds it: the wall-clock time, and its offset from UTC in microseconds when it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PythonTime {
    civil: civil::DateTime,
    offset_micros: Option<i64>,
}

impl PythonTime {
    /// A UTC time, as the app keeps them.
    pub(crate) fn utc(moment: Timestamp) -> Self {
        Self {
            civil: TimeZone::UTC.to_datetime(moment),
            offset_micros: Some(0),
        }
    }

    /// The moment; a time without an offset is taken as UTC, one past the moments jiff has as the first or last.
    pub(crate) fn timestamp(self) -> Timestamp {
        let offset = SignedDuration::from_micros(self.offset_micros.unwrap_or(0));
        let moment = TimeZone::UTC.to_timestamp(self.civil).ok();
        moment
            .and_then(|local| local.checked_sub(offset).ok())
            .unwrap_or(if self.civil.year() > 0 {
                Timestamp::MAX
            } else {
                Timestamp::MIN
            })
    }

    /// The time as `isoformat` writes it: microseconds only when there are some, the offset when there is one.
    pub(crate) fn isoformat(self) -> String {
        let civil = self.civil;
        let mut out = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            civil.year(),
            civil.month(),
            civil.day(),
            civil.hour(),
            civil.minute(),
            civil.second()
        );
        let micros = civil.subsec_nanosecond() / 1000;
        if micros != 0 {
            let _ = write!(out, ".{micros:06}");
        }
        if let Some(offset) = self.offset_micros {
            out.push_str(&format_offset(offset));
        }
        out
    }
}

/// An offset as Python's `_format_offset` writes it: `+HH:MM`, then `:SS` and `.ffffff` when there are some.
fn format_offset(offset: i64) -> String {
    let sign = if offset < 0 { '-' } else { '+' };
    let offset = offset.unsigned_abs();
    let (seconds, micros) = (offset / 1_000_000, offset % 1_000_000);
    let mut out = format!("{sign}{:02}:{:02}", seconds / 3600, seconds / 60 % 60);
    if seconds % 60 != 0 || micros != 0 {
        let _ = write!(out, ":{:02}", seconds % 60);
    }
    if micros != 0 {
        let _ = write!(out, ".{micros:06}");
    }
    out
}

/// What `datetime.fromisoformat` reads from `text` (UTF-16 units: Python's text may hold a lone surrogate).
pub(crate) fn fromisoformat(text: &[u16]) -> Option<PythonTime> {
    let bytes = utf8_with_separator(text)?;
    let separator = find_separator(&bytes)?;
    let date = parse_date(&bytes)?;
    let mut time = Time::default();
    if bytes.len() > separator {
        let start = separator + lead_length(bytes[separator]);
        time = parse_time(&bytes, start, bytes.len().max(start))?;
    }
    build(date, time)
}

/// `text` in UTF-8, a surrogate at a place the separator can be (7, 8 or 10) taken as `T` first; `None` when
/// it is shorter than 7 characters or holds another surrogate.
fn utf8_with_separator(text: &[u16]) -> Option<Vec<u8>> {
    let mut points: Vec<Result<char, u16>> = char::decode_utf16(text.iter().copied())
        .map(|point| point.map_err(|error| error.unpaired_surrogate()))
        .collect();
    if points.len() < 7 {
        return None;
    }
    if let Some(place) = [7, 8, 10]
        .into_iter()
        .take_while(|place| *place < points.len())
        .find(|place| points[*place].is_err())
    {
        points[place] = Ok('T');
    }
    let text: Option<String> = points.into_iter().map(Result::ok).collect();
    text.map(String::into_bytes)
}

/// The byte at `at`, or 0 past the end (the C code reads the text's closing NUL).
fn byte(bytes: &[u8], at: usize) -> u8 {
    bytes.get(at).copied().unwrap_or(0)
}

/// How many bytes the character starting with `lead` takes, as the C code counts them.
fn lead_length(lead: u8) -> usize {
    match (lead & 0x80, lead & 0xF0) {
        (0, _) => 1,
        (_, 0xE0) => 3,
        (_, 0xF0) => 4,
        _ => 2,
    }
}

/// `count` digits from `at`, and where they end.
fn digits(bytes: &[u8], at: usize, count: usize) -> Option<(i64, usize)> {
    (at..at + count).try_fold((0, at + count), |(value, end), place| {
        let digit = byte(bytes, place).wrapping_sub(b'0');
        (digit <= 9).then_some((value * 10 + i64::from(digit), end))
    })
}

/// The time, when every part is in range (`datetime(…)` and `timezone(…)`).
fn build(date: civil::Date, time: Time) -> Option<PythonTime> {
    if time
        .offset_micros
        .is_some_and(|offset| offset.abs() >= DAY_MICROS)
    {
        return None;
    }
    let [hour, minute, second, micros] = time.clock;
    let clock = civil::Time::new(
        i8::try_from(hour).ok()?,
        i8::try_from(minute).ok()?,
        i8::try_from(second).ok()?,
        i32::try_from(micros * 1000).ok()?,
    )
    .ok()?;
    Some(PythonTime {
        civil: date.to_datetime(clock),
        offset_micros: time.offset_micros,
    })
}
