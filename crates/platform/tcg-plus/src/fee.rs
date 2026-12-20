/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.305550
+ Revised: 	2026/12/20 01:12:03.576708
*/

//! The entry fee: TCG+'s `entryFee` ("7.000", sometimes a number) in its currency (`"eur"`, `"EUR"` or `"€"`),
//! read as the Python app read it, `int((Decimal(str(amount)) * 100).to_integral_value())`: Python's decimal
//! grammar, its context of 28 significant digits and exponents up to 999999, and halves rounded to even.

use crate::values::clean_text;
use bounty_board_core::money::Money;
use bounty_board_core::pricing::SYMBOLS;
use bounty_board_core::python::json::python_str;
use bounty_board_core::text::{decimal_value, strip};
use serde_json::Value;

/// Significant digits of Python's default decimal context.
const PRECISION: usize = 28;
/// The largest adjusted exponent of Python's default decimal context.
const MAX_EXPONENT: i64 = 999_999;

/// The fee, or `None` when there is no amount or currency, or the amount is unreadable or negative.
pub fn entry_fee(amount: Option<&Value>, currency: Option<&Value>) -> Option<Money> {
    let code = currency_code(&clean_text(currency));
    let missing =
        matches!(amount, None | Some(Value::Null)) || amount == Some(&Value::String(String::new()));
    if missing || code.is_empty() {
        return None;
    }
    let minor = minor_units(&python_str(amount?))?;
    (minor >= 0).then(|| Money::new(minor, code))
}

/// A currency's ISO code from what TCG+ writes: a symbol, or a code in any case.
fn currency_code(text: &str) -> String {
    SYMBOLS
        .iter()
        .find(|(symbol, _)| *symbol == text)
        .map_or_else(|| text.to_uppercase(), |(_, code)| (*code).to_owned())
}

/// A finite decimal: its sign, its digits and the power of ten they are scaled by.
#[derive(Debug, PartialEq, Eq)]
struct Decimal {
    negative: bool,
    digits: String,
    exponent: i64,
}

/// `text` times 100, rounded to a whole number (halves to even); `None` for anything Python's `Decimal` can't
/// read, an infinity or NaN, an overflow, or a number past an `i64`.
fn minor_units(text: &str) -> Option<i64> {
    let mut number = parse_decimal(text)?;
    if number.digits == "0" {
        return Some(0); // zero stays zero, whatever its exponent (Python clamps it)
    }
    number.exponent += 2;
    round_to_precision(&mut number);
    let adjusted = number.exponent + i64::try_from(number.digits.len()).ok()? - 1;
    if adjusted > MAX_EXPONENT {
        return None;
    }
    let whole = integral(&number)?;
    if number.negative {
        Some(-whole)
    } else {
        Some(whole)
    }
}

/// Python's decimal grammar: spaces around, a sign, digits with an optional point, an optional exponent; any `_`
/// ignored; digits of any script.
fn parse_decimal(text: &str) -> Option<Decimal> {
    let ascii: String = strip(text)
        .chars()
        .map(|c| {
            if c.is_ascii() {
                Some(c)
            } else {
                char::from_digit(decimal_value(c)?, 10)
            }
        })
        .collect::<Option<_>>()?;
    let ascii = ascii.replace('_', ""); // Python's `Decimal` drops every `_`, wherever it is
    let (negative, unsigned) = match ascii.as_bytes().first()? {
        b'-' => (true, &ascii[1..]),
        b'+' => (false, &ascii[1..]),
        _ => (false, ascii.as_str()),
    };
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(at) => (&unsigned[..at], parse_exponent(&unsigned[at + 1..])?),
        None => (unsigned, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all_digits = whole
        .bytes()
        .chain(fraction.bytes())
        .all(|b| b.is_ascii_digit());
    if !all_digits || whole.len() + fraction.len() == 0 {
        return None;
    }
    let digits = format!("{whole}{fraction}");
    let digits = digits.trim_start_matches('0');
    Some(Decimal {
        negative,
        digits: if digits.is_empty() {
            "0".to_owned()
        } else {
            digits.to_owned()
        },
        exponent: exponent.checked_sub(i64::try_from(fraction.len()).ok()?)?,
    })
}

fn parse_exponent(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // past 10^12 an exponent can only overflow (or, negative, round to nothing): kept in range
    let digits = digits.trim_start_matches('0');
    let size = if digits.len() > 12 {
        10_i64.pow(12)
    } else {
        digits.parse().unwrap_or(0)
    };
    Some(if text.starts_with('-') { -size } else { size })
}

/// The context's rounding: at most [`PRECISION`] significant digits, halves to even.
fn round_to_precision(number: &mut Decimal) {
    while number.digits.len() > PRECISION {
        let drop = number.digits.len() - PRECISION;
        let (kept, dropped) = number.digits.split_at(PRECISION);
        number.digits = round_half_even(kept, dropped);
        number.exponent += i64::try_from(drop).unwrap_or(i64::MAX);
    }
}

/// `kept` rounded by the digits `dropped` after it, halves to even.
fn round_half_even(kept: &str, dropped: &str) -> String {
    let first = dropped.as_bytes().first().copied().unwrap_or(b'0');
    let rest_zero = dropped.bytes().skip(1).all(|b| b == b'0');
    let odd = kept.as_bytes().last().is_some_and(|b| (b - b'0') % 2 == 1);
    let up = first > b'5' || (first == b'5' && (!rest_zero || odd));
    if !up {
        return kept.to_owned();
    }
    let mut digits: Vec<u8> = kept.bytes().collect();
    for digit in digits.iter_mut().rev() {
        if *digit == b'9' {
            *digit = b'0';
        } else {
            *digit += 1;
            return String::from_utf8(digits).unwrap_or_default();
        }
    }
    format!("1{}", String::from_utf8(digits).unwrap_or_default())
}

/// The number's whole value, halves to even; `None` past an `i64`.
fn integral(number: &Decimal) -> Option<i64> {
    let digits = &number.digits;
    if number.exponent >= 0 {
        let zeros = usize::try_from(number.exponent).ok()?.min(20);
        return format!("{digits}{}", "0".repeat(zeros)).parse().ok();
    }
    let places = usize::try_from(-number.exponent).ok()?;
    if places > digits.len() {
        return Some(0); // below 0.1: rounds to nothing
    }
    let (whole, fraction) = digits.split_at(digits.len() - places);
    let whole = if whole.is_empty() { "0" } else { whole };
    round_half_even(whole, fraction).parse().ok()
}
