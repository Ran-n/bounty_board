/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:26:01.054151
+ Revised: 	2026/12/19 23:00:07.201264
*/

//! A store event's clock as `store_event.timezone` keeps it: an IANA name, or a fixed offset (`+05:30`; `UTC` for
//! none) when the event's clock had no name.

use bounty_board_core::store::StoreError;
use jiff::ZonedDateTime;
use jiff::tz::{Offset, TimeZone};

const TARGET: &str = "bounty_board::database";

/// The name of the clock `moment` is on.
pub(crate) fn zone_name(moment: &ZonedDateTime) -> String {
    if let Some(name) = moment.time_zone().iana_name() {
        return name.to_owned();
    }
    let minutes = whole_minutes(moment.offset().seconds());
    if minutes == 0 {
        return "UTC".to_owned();
    }
    let sign = if minutes < 0 { '-' } else { '+' };
    let minutes = minutes.unsigned_abs();
    format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}

/// `seconds` in whole minutes, a half rounded to the even one (Python's `round`).
fn whole_minutes(seconds: i32) -> i32 {
    let (minutes, rest) = (seconds.div_euclid(60), seconds.rem_euclid(60));
    if rest > 30 || (rest == 30 && minutes % 2 != 0) {
        minutes + 1
    } else {
        minutes
    }
}

/// The clock [`zone_name`] named. An unknown name is an error, never UTC: the wall times would be wrong.
pub(crate) fn zone(name: &str) -> Result<TimeZone, StoreError> {
    if let Some(offset) = fixed_offset(name) {
        return offset.map(TimeZone::fixed);
    }
    TimeZone::get(name).map_err(|error| {
        tracing::error!(target: TARGET, "a stored store event names the unknown time zone {name:?}: {error}");
        StoreError::Failed(format!("No time zone found with key {name}"))
    })
}

/// `±HH:MM` as an offset; `None` when `name` isn't one.
fn fixed_offset(name: &str) -> Option<Result<Offset, StoreError>> {
    let bytes = name.as_bytes();
    let shaped = bytes.len() == 6
        && matches!(bytes[0], b'+' | b'-')
        && bytes[3] == b':'
        && [1, 2, 4, 5].iter().all(|&i| bytes[i].is_ascii_digit());
    if !shaped {
        return None;
    }
    let digit = |i: usize| i32::from(bytes[i] - b'0');
    let number = |i: usize| digit(i) * 10 + digit(i + 1);
    let seconds = number(1) * 3600 + number(4) * 60;
    let seconds = if bytes[0] == b'-' { -seconds } else { seconds };
    // Python's `dt.timezone` refuses a day or more (jiff would take up to 26 hours).
    let offset = Offset::from_seconds(seconds)
        .ok()
        .filter(|_| seconds.abs() < 86_400);
    Some(offset.ok_or_else(|| {
        StoreError::Failed(format!(
            "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24), not {name}"
        ))
    }))
}
