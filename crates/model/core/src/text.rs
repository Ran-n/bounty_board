/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.788252
+ Revised: 	2026/12/15 12:57:02.788252
*/

//! Python's own string rules, where Rust's differ and the result would show: `str.casefold`, `str.split()` and
//! `str.strip()` (Python's whitespace), `str.isdigit`, and `int()` of any decimal digits. Every rule here was
//! ported from Python code that used them, so text compares, cuts and counts exactly as it did there.

use crate::unicode_tables::{DIGIT_ZEROS, DIGITS, FOLDS, SPACES};

/// Python's `str.isspace` for one character.
pub fn is_space(c: char) -> bool {
    SPACES.binary_search(&c).is_ok()
}

/// Python's `str.split()`: the words between runs of whitespace, none empty.
pub fn split_whitespace(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_space).filter(|word| !word.is_empty())
}

/// Python's `str.strip()`: `text` without the whitespace at either end.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// Python's `" ".join(text.split())`: single-spaced, trimmed.
pub fn single_spaced(text: &str) -> String {
    split_whitespace(text).collect::<Vec<_>>().join(" ")
}

/// Python's `str.casefold`: the full Unicode case folding, for caseless comparison ("Straße" = "STRASSE").
pub fn casefold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match FOLDS.binary_search_by_key(&c, |(from, _)| *from) {
            Ok(at) => out.push_str(FOLDS[at].1),
            Err(_) => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// Python's `str.isdigit` for one character: decimal digits of any script, and the superscript and circled ones.
pub fn is_digit(c: char) -> bool {
    let code = u32::from(c);
    let at = DIGITS.partition_point(|(_, last)| *last < code);
    DIGITS
        .get(at)
        .is_some_and(|(first, last)| (*first..=*last).contains(&code))
}

/// The value of a decimal digit of any script (`'7'`, `'٧'`, `'７'`), as Python's `int()` reads it.
pub fn decimal_value(c: char) -> Option<u32> {
    let code = u32::from(c);
    let at = DIGIT_ZEROS.partition_point(|zero| *zero <= code);
    let zero = DIGIT_ZEROS.get(at.checked_sub(1)?)?;
    let value = code - zero;
    (value < 10).then_some(value)
}

/// Python's `int(text)` for a run of decimal digits of any script; `None` when it has anything else, is empty or
/// is too big for an `i64`.
pub fn parse_int(text: &str) -> Option<i64> {
    if text.is_empty() {
        return None;
    }
    text.chars().try_fold(0_i64, |total, c| {
        total
            .checked_mul(10)?
            .checked_add(i64::from(decimal_value(c)?))
    })
}
