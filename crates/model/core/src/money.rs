/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:00.378371
+ Revised: 	2026/12/15 12:57:00.378371
*/

//! Money values: an amount in hundredths with its currency, written as a price is, and a ticket price checked.

use jiff::Timestamp;
use std::fmt;

/// How a price in each currency is written; the others as `12 SEK`.
pub const DISPLAY: [(&str, &str); 8] = [
    ("EUR", "€"),
    ("GBP", "£"),
    ("USD", "$"),
    ("CAD", "CA$"),
    ("AUD", "A$"),
    ("NZD", "NZ$"),
    ("MXN", "MX$"),
    ("BRL", "R$"),
];
/// An amount of money.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Money {
    /// Amount in hundredths (cents), whatever the currency.
    pub amount_minor: i64,
    /// ISO code, or `$` when the page never says which dollar.
    pub currency: String,
}

impl Money {
    pub fn new(amount_minor: i64, currency: impl Into<String>) -> Self {
        Self {
            amount_minor,
            currency: currency.into(),
        }
    }

    /// As a price is written: `€38`, `€38.50`, `CA$41`, `25,000 CLP`.
    pub fn label(&self) -> String {
        let (whole, cents) = (
            self.amount_minor.div_euclid(100),
            self.amount_minor.rem_euclid(100),
        );
        let mut number = grouped(whole);
        if cents != 0 {
            number.push_str(&format!(".{cents:02}"));
        }
        match lookup(&DISPLAY, &self.currency) {
            Some(symbol) => format!("{symbol}{number}"),
            None if self.currency == "$" => format!("${number}"),
            None => format!("{number} {}", self.currency),
        }
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label())
    }
}

/// What is known about one Regional's entry price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketPrice {
    /// `None`: the ticket page was read but showed no price.
    pub money: Option<Money>,
    pub checked_at: Timestamp,
}

/// `whole` with a comma between thousands, as Python's `f"{whole:,}"`.
fn grouped(whole: i64) -> String {
    let digits = whole.unsigned_abs().to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if whole < 0 {
        out.insert(0, '-');
    }
    out
}

pub(crate) fn lookup(table: &[(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, value)| *value)
}
