/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:00.605027
+ Revised: 	2026/12/20 02:48:22.140349
*/

//! Picking the Regional entry price out of a ticket page's text.
//!
//! Ticket pages belong to each organizer (Weezevent, RK9, Humanitix, their own shop...), so there is no shared
//! layout. [`find_ticket_price`] scores every amount by the words just before and after it: Regional/entry/price
//! words count for it; side events, Treasure Cups, spectators, booking fees and vouchers count against it. Free
//! (0) amounts are ignored.

use crate::dates::compiled;
use crate::money::{Money, lookup};
use crate::python::numbers::parse_int;
use regex::{Captures, Regex};
use std::{collections::HashMap, sync::LazyLock};

/// Unambiguous symbols and their currency. A bare `$` keeps `$` unless the page says which dollar.
pub const SYMBOLS: [(&str, &str); 8] = [
    ("€", "EUR"),
    ("£", "GBP"),
    ("R$", "BRL"),
    ("CA$", "CAD"),
    ("A$", "AUD"),
    ("NZ$", "NZD"),
    ("MX$", "MXN"),
    ("US$", "USD"),
];
/// ISO codes recognised next to an amount.
pub const CODES: [&str; 15] = [
    "EUR", "GBP", "USD", "CAD", "AUD", "NZD", "MXN", "CLP", "BRL", "SEK", "DKK", "NOK", "CHF",
    "PLN", "CZK",
];
/// The currencies a bare `$` may stand for.
pub const DOLLARS: [&str; 6] = ["USD", "CAD", "AUD", "NZD", "MXN", "CLP"];
const KRONOR: [&str; 3] = ["SEK", "DKK", "NOK"];
/// Characters of text read before and after an amount to score it.
pub const BEFORE: usize = 120;
pub const AFTER: usize = 12;

const NUMBER: &str = r"\d{1,3}(?:[.,]\d{3})+(?:[.,]\d{1,2})?|\d+(?:[.,]\d{1,2})?";
const PRICE_WORDS: &str =
    r"price|preis|precio|preço|prix|cost|entry fee|inscri[cç][aã]o|inscripci[oó]n";

/// An amount: a symbol or code first, a code after, or a price label ("Price: 38"). Python's pattern also says the
/// code after an amount is not followed by a number ("Day 2 €38": the € belongs to 38); `regex` has no lookahead,
/// so [`amounts`] checks that.
static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    let mut symbols: Vec<&str> = SYMBOLS.iter().map(|(symbol, _)| *symbol).collect();
    symbols.sort_by_key(|symbol| std::cmp::Reverse(symbol.chars().count()));
    let symbols: Vec<String> = symbols.into_iter().map(regex::escape).collect();
    let (symbol, code) = (format!(r"{}|\$", symbols.join("|")), CODES.join("|"));
    compiled(&format!(
        r"(?i)(?P<pre>{symbol}|\b(?:{code})\b)\s?(?P<a>{NUMBER})(?:\s?(?P<post_code>{code})\b)?|(?P<b>{NUMBER})\s?(?P<post>€|\b(?:{code}|kr)\b)|(?P<label>(?:{PRICE_WORDS})\s*:)\s*(?P<c>{NUMBER})"
    ))
});
static NUMBER_AHEAD: LazyLock<Regex> = LazyLock::new(|| compiled(r"^\s?\d"));
static FOR: LazyLock<Regex> = LazyLock::new(|| {
    compiled(r"(?i)regional|entry|admission|player|competitor|price|preis|precio|preço|cost")
});
static STRONG: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?i)regional"));
static AGAINST: LazyLock<Regex> = LazyLock::new(|| {
    compiled(
        r"(?i)side event|treasure cup|spectator|visitor|voucher|extra grand battle|bundle|total|\+\s*$",
    )
});
static FEE_AFTER: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?i)^\s*(?:\w{3}\s+)?(?:fee|booking|service)"));
static PAGE_CURRENCY: LazyLock<Regex> = LazyLock::new(|| {
    compiled(&format!(
        r#""(?:currency|priceCurrency|currencyCode)"\s*:\s*"({})""#,
        CODES.join("|")
    ))
});
static SEPARATORS: LazyLock<Regex> = LazyLock::new(|| compiled(r"[.,]"));

/// Currency a shop page declares in its embedded JSON (Wix, Shopify, schema.org), or `""`.
pub fn page_currency(html: &str) -> String {
    PAGE_CURRENCY
        .captures(html)
        .and_then(|found| found.get(1))
        .map_or_else(String::new, |code| code.as_str().to_uppercase())
}

/// The most likely Regional entry price in `text` (plain text of a ticket page); `currency_hint` is the page's
/// currency when it declares one (or `""`).
///
/// Highest score wins; ties go to the amount the page repeats most, then to the first one.
pub fn find_ticket_price(text: &str, currency_hint: &str) -> Option<Money> {
    let mut scored: Vec<(i64, Money)> = Vec::new();
    for found in amounts(text) {
        let Some(money) = money(&found, currency_hint).filter(|m| m.amount_minor != 0) else {
            continue;
        };
        let whole = found.get(0).map_or(0..0, |m| m.range());
        let before = &text[chars_back(text, whole.start, BEFORE)..whole.start];
        let after = &text[whole.end..chars_ahead(text, whole.end, AFTER)];
        let mut score = self::score(before, after);
        if found.name("label").is_some() {
            score += 2; // "Price: 38" names itself as a price
        }
        if score >= 0 {
            scored.push((score, money));
        }
    }
    let mut counts: HashMap<&Money, usize> = HashMap::new();
    let mut first: HashMap<&Money, usize> = HashMap::new();
    for (at, (_, money)) in scored.iter().enumerate() {
        *counts.entry(money).or_default() += 1;
        first.entry(money).or_insert(at);
    }
    let rank =
        |(score, money): &(i64, Money)| (*score, counts[money], std::cmp::Reverse(first[money]));
    let best = scored.iter().max_by(|a, b| rank(a).cmp(&rank(b)))?;
    Some(best.1.clone())
}

/// Every amount in `text`, as Python's `finditer` finds them: a code after an amount that a number follows
/// ("2 €38") is no match there, and the search goes on from the next character.
fn amounts(text: &str) -> Vec<Captures<'_>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(captures) = AMOUNT.captures_at(text, from) {
        let whole = captures.get(0).map_or(from..from, |m| m.range());
        if captures.name("b").is_some() && NUMBER_AHEAD.is_match(&text[whole.end..]) {
            from = chars_ahead(text, whole.start, 1);
            continue;
        }
        from = whole.end.max(chars_ahead(text, whole.start, 1));
        found.push(captures);
    }
    found
}

/// The byte offset `count` characters before `at` (or the start).
fn chars_back(text: &str, at: usize, count: usize) -> usize {
    text[..at]
        .char_indices()
        .rev()
        .nth(count.saturating_sub(1))
        .map_or(0, |(offset, _)| offset)
}

/// The byte offset `count` characters after `at` (or the end).
fn chars_ahead(text: &str, at: usize, count: usize) -> usize {
    text[at..]
        .char_indices()
        .nth(count)
        .map_or(text.len(), |(offset, _)| at + offset)
}

fn score(before: &str, after: &str) -> i64 {
    if FEE_AFTER.is_match(after) {
        return -1;
    }
    let mut score = 0;
    if STRONG.is_match(before) {
        score += 3;
    }
    if FOR.is_match(before) {
        score += 2;
    }
    if AGAINST.is_match(before) {
        score -= 5;
    }
    score
}

fn money(found: &Captures<'_>, currency_hint: &str) -> Option<Money> {
    let group = |name: &str| found.name(name).map(|m| m.as_str());
    // Every alternative of the pattern has a number.
    let number = group("a").or_else(|| group("b")).or_else(|| group("c"))?;
    let marker = group("post_code")
        .or_else(|| group("pre"))
        .or_else(|| group("post"))
        .unwrap_or_default()
        .to_uppercase();
    let known = lookup(&SYMBOLS, &marker)
        .or_else(|| CODES.into_iter().find(|code| *code == marker))
        .unwrap_or_default();
    let hint_if = |allowed: &[&str], fallback: &'static str| {
        if allowed.contains(&currency_hint) {
            currency_hint.to_owned()
        } else {
            fallback.to_owned()
        }
    };
    let currency = match marker.as_str() {
        "KR" => hint_if(&KRONOR, "SEK"),
        "$" => hint_if(&DOLLARS, "$"),
        _ if known.is_empty() => currency_hint.to_owned(),
        _ => known.to_owned(),
    };
    if currency.is_empty() {
        return None;
    }
    let Some(amount) = minor(number) else {
        tracing::debug!(target: "bounty_board::pricing", number, "an amount too big to be a price");
        return None;
    };
    Some(Money::new(amount, currency))
}

/// Hundredths from "1.234,56", "1,234.56", "38,00", "25.000" (thousands), "38"; `None` past an `i64`.
fn minor(number: &str) -> Option<i64> {
    let last_sep = number.rfind([',', '.']);
    let (whole, frac) = match last_sep {
        Some(at) if matches!(number[at + 1..].chars().count(), 1 | 2) => {
            let frac = &number[at + 1..];
            let padded = if frac.chars().count() == 1 {
                format!("{frac}0")
            } else {
                frac.to_owned()
            };
            (&number[..at], padded)
        }
        _ => (number, "00".to_owned()),
    };
    // The pattern starts every number with a digit, so the whole part is never empty.
    let whole = parse_int(&SEPARATORS.replace_all(whole, ""))?;
    whole.checked_mul(100)?.checked_add(parse_int(&frac)?)
}
