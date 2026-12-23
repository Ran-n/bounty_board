/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:55:22.499502
+ Revised: 	2026/12/15 15:55:22.499502
*/

//! The time of day and the offset of an ISO time, as the C code of `datetime.fromisoformat` reads them.

use super::{byte, digits};

/// A time of day and its offset, as the C code reads them.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Time {
    pub(super) clock: [i64; 4],
    pub(super) offset_micros: Option<i64>,
}

/// The time from `start` to `end` (`parse_isoformat_time`).
pub(super) fn parse_time(bytes: &[u8], start: usize, end: usize) -> Option<Time> {
    let mut zone = start;
    while !matches!(byte(bytes, zone), b'Z' | b'+' | b'-') {
        zone += 1;
        if zone >= end {
            break;
        }
    }
    let (clock, rest) = parse_clock(bytes, start, zone)?;
    if zone >= end {
        return (!rest).then_some(Time {
            clock,
            offset_micros: None,
        });
    }
    if byte(bytes, zone) == b'Z' {
        let utc = Time {
            clock,
            offset_micros: Some(0),
        };
        return (byte(bytes, zone + 1) == 0).then_some(utc);
    }
    let sign = if byte(bytes, zone) == b'-' { -1 } else { 1 };
    let ([hours, minutes, seconds, micros], rest) = parse_clock(bytes, zone + 1, end)?;
    let offset = ((hours * 3600 + minutes * 60 + seconds) * 1_000_000 + micros) * sign;
    (!rest).then_some(Time {
        clock,
        offset_micros: Some(offset),
    })
}

/// `HH[:?MM[:?SS[{.,}f…]]]` from `start` up to `end` (`parse_hh_mm_ss_ff`): hours, minutes, seconds and
/// microseconds, and whether something other than the end follows.
fn parse_clock(bytes: &[u8], start: usize, end: usize) -> Option<([i64; 4], bool)> {
    let mut clock = [0; 4];
    let mut at = start;
    let mut colons = true;
    for part in 0..3 {
        (clock[part], at) = digits(bytes, at, 2)?;
        let next = byte(bytes, at);
        at += 1;
        if part == 0 {
            colons = next == b':';
        }
        match next {
            _ if at >= end => return Some((clock, next != 0)),
            b':' if colons => {}
            b'.' | b',' => break,
            _ if !colons => at -= 1,
            _ => return None,
        }
    }
    let (micros, rest) = parse_fraction(bytes, at, end)?;
    clock[3] = micros;
    Some((clock, rest))
}

/// Up to six digits of a fraction of a second as microseconds (more are dropped), and whether something other
/// than the end follows.
fn parse_fraction(bytes: &[u8], at: usize, end: usize) -> Option<(i64, bool)> {
    let count = end.saturating_sub(at).min(6);
    let (value, mut at) = digits(bytes, at, count)?;
    let micros = value * 10_i64.pow(u32::try_from(6 - count).unwrap_or_default());
    while byte(bytes, at).is_ascii_digit() {
        at += 1;
    }
    Some((micros, byte(bytes, at) != 0))
}
