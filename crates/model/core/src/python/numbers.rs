/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.023451
+ Revised: 	2026/12/22 15:35:58.324287
*/

//! Python's `int()` and `float()` of a string, where Rust's parsers differ: whitespace (Python's set) around the
//! number, a sign, digits of any script, and `_` between two digits (PEP 515). Stored field values, the
//! dates and prices of pages and the services' answers are read with them, as the Python app read them.

use crate::text::{decimal_value, strip};

/// The most digits Python's `int()` turns into a whole number (`sys.get_int_max_str_digits()`, 4300 by default); a
/// longer one is refused.
pub const MAX_INT_DIGITS: usize = 4300;

/// A whole number Python reads, as an `i64` holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WholeNumber {
    /// The number itself.
    Fits(i64),
    /// A number past an `i64` (Python's integers have no limit): the nearest `i64`, on its side of zero.
    Past(i64),
}

impl WholeNumber {
    /// The number, or the nearest `i64` to it.
    pub fn nearest(self) -> i64 {
        match self {
            Self::Fits(number) | Self::Past(number) => number,
        }
    }
}

/// Python's `int(text)`; `None` when Python raises `ValueError`, or when the number is too big for an `i64`
/// (Python's integers have no limit: [`parse_whole`] tells those apart).
pub fn parse_int(text: &str) -> Option<i64> {
    match parse_whole(text)? {
        WholeNumber::Fits(number) => Some(number),
        WholeNumber::Past(_) => None,
    }
}

/// Python's `int(text)` as an `i64` holds it; `None` when Python raises `ValueError`.
pub fn parse_whole(text: &str) -> Option<WholeNumber> {
    let ascii = ascii_digits(strip(text))?;
    let (negative, digits) = match ascii.as_bytes().first()? {
        b'-' => (true, &ascii[1..]),
        b'+' => (false, &ascii[1..]),
        _ => (false, ascii.as_str()),
    };
    let digits = without_separators(digits)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let held = digits
        .parse::<i128>()
        .ok()
        .and_then(|magnitude| i64::try_from(if negative { -magnitude } else { magnitude }).ok());
    Some(held.map_or(
        WholeNumber::Past(if negative { i64::MIN } else { i64::MAX }),
        WholeNumber::Fits,
    ))
}

/// Python's `float(text)`; `None` when Python raises `ValueError`.
pub fn parse_float(text: &str) -> Option<f64> {
    let ascii = ascii_digits(strip(text))?;
    let unsigned = ascii.trim_start_matches(['+', '-']);
    if ascii.len() - unsigned.len() > 1 {
        return None;
    }
    let word = unsigned.to_ascii_lowercase();
    if ["inf", "infinity", "nan"].contains(&word.as_str()) {
        return ascii.parse().ok();
    }
    let number = without_separators(&ascii)?;
    let grammar = number
        .bytes()
        .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b));
    if !grammar {
        return None;
    }
    number.parse().ok()
}

/// `text` with every decimal digit of another script as its ASCII digit; `None` when anything else is not ASCII
/// (Python reads only digits and spaces of other scripts in a number).
fn ascii_digits(text: &str) -> Option<String> {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                Some(c)
            } else {
                let digit = decimal_value(c)?;
                char::from_digit(digit, 10)
            }
        })
        .collect()
}

/// `text` without its `_` separators, each of which must sit between two digits; `None` otherwise.
fn without_separators(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    for (at, byte) in bytes.iter().enumerate() {
        if *byte == b'_' {
            let before = at.checked_sub(1).and_then(|i| bytes.get(i));
            let after = bytes.get(at + 1);
            if !before.is_some_and(u8::is_ascii_digit) || !after.is_some_and(u8::is_ascii_digit) {
                return None;
            }
        }
    }
    Some(text.replace('_', ""))
}
