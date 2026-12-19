/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.382936
+ Revised: 	2026/12/15 15:07:06.382936
*/

//! The time of day and the offset after the date (CPython's `parse_isoformat_time` and `parse_hh_mm_ss_ff`).

use super::Text;

/// The time and its offset (CPython's `parse_isoformat_time`): `[hour, minute, second, microsecond]`.
pub(super) fn parse_time(text: &Text<'_>) -> Option<([i64; 4], Option<i64>)> {
    let end = text.len();
    let mut zone = 0;
    loop {
        if matches!(text.at(zone), b'Z' | b'+' | b'-') {
            break;
        }
        zone += 1;
        if zone >= end {
            break;
        }
    }
    let (more, time) = clock(text, 0, zone)?;
    if zone == end {
        return (!more).then_some((time, None));
    }
    if text.at(zone) == b'Z' {
        return (text.at(zone + 1) == 0).then_some((time, Some(0)));
    }
    let sign = if text.at(zone) == b'-' { -1 } else { 1 };
    let (more, [hours, minutes, seconds, micros]) = clock(text, zone + 1, end)?;
    if more {
        return None;
    }
    let offset = ((hours * 3600 + minutes * 60 + seconds) * 1_000_000 + micros) * sign;
    Some((time, Some(offset)))
}

/// `HH[:?MM[:?SS[{.,}ffffff]]]` from `start` to `end` (CPython's `parse_hh_mm_ss_ff`); whether more text follows.
fn clock(text: &Text<'_>, start: usize, end: usize) -> Option<(bool, [i64; 4])> {
    let mut values = [0; 4];
    let mut at = start;
    let mut separated = true;
    for field in 0..3 {
        values[field] = text.digits(at, 2)?;
        let next = text.at(at + 2);
        at += 3;
        if field == 0 {
            separated = next == b':';
        }
        if at >= end {
            return Some((next != 0, values));
        }
        if separated && next == b':' {
            continue;
        }
        if next == b'.' || next == b',' {
            break;
        }
        if separated {
            return None;
        }
        at -= 1;
    }
    let count = (end - at).min(6);
    let fraction = text.digits(at, count)?;
    values[3] = fraction * 10_i64.pow(u32::try_from(6 - count).ok()?);
    at += count;
    while text.at(at).is_ascii_digit() {
        at += 1;
    }
    Some((text.at(at) != 0, values))
}
