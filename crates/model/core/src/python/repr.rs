/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:00.982931
+ Revised: 	2026/12/20 01:59:01.397189
*/

//! Python's `repr()` and `str()` of what JSON holds: text, floats, and whole values of any kind of tree.
//!
//! The trees differ (a `serde_json` value, one keeping lone surrogates, one whose integers have every digit), the
//! writing doesn't: each says what its nodes are ([`Pythonic`]) and [`str_of`] and [`repr_of`] write them.

use super::printable::is_refused;
use serde_json::Value;
use std::borrow::Cow;
use std::fmt::Write;

/// A value of some JSON tree, as Python's `json.loads` would hold it.
pub trait Pythonic<'a>: Copy {
    fn view(self) -> View<'a, Self>;
}

/// What one value is, its children as values of the same tree.
#[derive(Debug, Clone, PartialEq)]
pub enum View<'a, T> {
    /// `None`.
    Nothing,
    Bool(bool),
    /// A whole number's digits, `-` before a negative one: Python's have no limit.
    Int(Cow<'a, str>),
    Float(f64),
    Text(Text<'a>),
    List(Vec<T>),
    /// An object's names and values, in its order.
    Object(Vec<(Text<'a>, T)>),
}

/// A text: Rust's, or UTF-16 units that may hold a lone surrogate, as Python's may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Text<'a> {
    Str(&'a str),
    Units(&'a [u16]),
}

impl<'a> Pythonic<'a> for &'a Value {
    fn view(self) -> View<'a, Self> {
        match self {
            Value::Array(items) => View::List(items.iter().collect()),
            Value::Object(fields) => View::Object(
                fields
                    .iter()
                    .map(|(name, item)| (Text::Str(name), item))
                    .collect(),
            ),
            scalar => scalar_view(scalar),
        }
    }
}

/// The view of a `serde_json` value without children (an empty list for a container, whose children its tree
/// views its own way).
pub(super) fn scalar_view<'a, T>(value: &'a Value) -> View<'a, T> {
    match value {
        Value::Null => View::Nothing,
        Value::Bool(flag) => View::Bool(*flag),
        Value::Number(number) => match number.as_f64().filter(|_| number.is_f64()) {
            Some(float) => View::Float(float),
            None => View::Int(Cow::Owned(number.to_string())),
        },
        Value::String(text) => View::Text(Text::Str(text)),
        Value::Array(_) | Value::Object(_) => View::List(Vec::new()),
    }
}

/// Python's `str()` of a value: text as it is (a lone surrogate, which a Rust string can't hold, as U+FFFD),
/// anything else as [`repr_of`] (`None`, `True`, `1e+22`, `[1, 'a']`).
pub fn str_of<'a>(value: impl Pythonic<'a>) -> String {
    match value.view() {
        View::Text(Text::Str(text)) => text.to_owned(),
        View::Text(Text::Units(units)) => String::from_utf16_lossy(units),
        _ => repr_of(value),
    }
}

/// What is left to write of a value.
enum Step<'a, T> {
    Value(T),
    Name(Text<'a>),
    Mark(&'static str),
}

/// Python's `repr()` of a value. What is left is kept on a stack of its own, so a deeply nested value never
/// deepens the call stack.
pub fn repr_of<'a>(value: impl Pythonic<'a>) -> String {
    let mut out = String::new();
    let mut left = vec![Step::Value(value)];
    while let Some(step) = left.pop() {
        match step {
            Step::Mark(mark) => out.push_str(mark),
            Step::Name(text) => write_text(text, &mut out),
            Step::Value(value) => write_value(value, &mut out, &mut left),
        }
    }
    out
}

/// Writes a scalar, or puts a container's parts on the stack (the last one first).
fn write_value<'a, T: Pythonic<'a>>(value: T, out: &mut String, left: &mut Vec<Step<'a, T>>) {
    match value.view() {
        View::Nothing => out.push_str("None"),
        View::Bool(flag) => out.push_str(if flag { "True" } else { "False" }),
        View::Int(digits) => out.push_str(&digits),
        View::Float(number) => out.push_str(&float_repr(number)),
        View::Text(text) => write_text(text, out),
        View::List(items) => {
            out.push('[');
            left.push(Step::Mark("]"));
            for (at, item) in items.into_iter().enumerate().rev() {
                left.push(Step::Value(item));
                left.push(Step::Mark(between(at)));
            }
        }
        View::Object(fields) => {
            out.push('{');
            left.push(Step::Mark("}"));
            for (at, (name, item)) in fields.into_iter().enumerate().rev() {
                left.push(Step::Value(item));
                left.push(Step::Mark(": "));
                left.push(Step::Name(name));
                left.push(Step::Mark(between(at)));
            }
        }
    }
}

/// What comes before a container's part `at`.
fn between(at: usize) -> &'static str {
    if at == 0 { "" } else { ", " }
}

/// A float as Python's `repr` writes it: `nan`, `inf` and `-inf`; else the shortest digits that read back the
/// same, positional from 1e-4 up to 1e16 (`1.0`, `0.0001`), scientific outside (`1e+16`, `1.5e-07`).
pub fn float_repr(number: f64) -> String {
    if number.is_nan() {
        return "nan".to_owned();
    }
    if number.is_infinite() {
        return if number > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    let scientific = format!("{number:e}"); // the shortest digits: "-1.5e-7"
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or_default();
    let sign = if mantissa.starts_with('-') { "-" } else { "" };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    if (-4..16).contains(&exponent) {
        return format!("{sign}{}", positional(&digits, exponent));
    }
    let (first, rest) = digits.split_at(1);
    let point = if rest.is_empty() { "" } else { "." };
    let exponent_sign = if exponent < 0 { '-' } else { '+' };
    format!(
        "{sign}{first}{point}{rest}e{exponent_sign}{:02}",
        exponent.unsigned_abs()
    )
}

/// `digits` (the first one in the units place times 10^`exponent`) written with a decimal point.
fn positional(digits: &str, exponent: i32) -> String {
    if exponent < 0 {
        let zeros = "0".repeat(usize::try_from(-exponent - 1).unwrap_or_default());
        return format!("0.{zeros}{digits}");
    }
    let whole = usize::try_from(exponent + 1).unwrap_or_default();
    if digits.len() <= whole {
        return format!("{digits:0<whole$}.0");
    }
    let (integer, fraction) = digits.split_at(whole);
    format!("{integer}.{fraction}")
}

/// A float as Python's `json.dumps` writes it: its `repr`, but `NaN`, `Infinity` and `-Infinity`.
pub fn float_json(number: f64) -> String {
    match number {
        nan if nan.is_nan() => "NaN".to_owned(),
        f64::INFINITY => "Infinity".to_owned(),
        f64::NEG_INFINITY => "-Infinity".to_owned(),
        finite => float_repr(finite),
    }
}

/// Text as Python's `repr` writes it: single quotes unless it holds one and no double quote; the backslash, the
/// quote, `\t`, `\n`, `\r` and every character Python doesn't count as printable escaped.
pub fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    write_text(Text::Str(text), &mut out);
    out
}

/// A list of texts as Python's `repr` (`%r`) writes it: `['a', "b's"]`.
pub fn texts_repr(texts: &[String]) -> String {
    let quoted: Vec<String> = texts.iter().map(|text| quoted(text)).collect();
    format!("[{}]", quoted.join(", "))
}

fn write_text(text: Text<'_>, out: &mut String) {
    match text {
        Text::Str(text) => write_points(text.chars().map(Ok), out),
        Text::Units(units) => write_points(
            char::decode_utf16(units.iter().copied())
                .map(|point| point.map_err(|lone| u32::from(lone.unpaired_surrogate()))),
            out,
        ),
    }
}

/// The `repr` of a text's code points, an `Err` being a lone surrogate's (escaped, as Python does).
fn write_points(points: impl Iterator<Item = Result<char, u32>> + Clone, out: &mut String) {
    let has = |quote: char| points.clone().any(|point| point == Ok(quote));
    let quote = if has('\'') && !has('"') { '"' } else { '\'' };
    out.push(quote);
    for point in points {
        match point {
            Ok('\\') => out.push_str("\\\\"),
            Ok('\t') => out.push_str("\\t"),
            Ok('\n') => out.push_str("\\n"),
            Ok('\r') => out.push_str("\\r"),
            Ok(c) if c == quote => out.extend(['\\', c]),
            Ok(c) if is_printable(c) => out.push(c),
            Ok(c) => write_escape(u32::from(c), out),
            Err(surrogate) => write_escape(surrogate, out),
        }
    }
    out.push(quote);
}

/// Python's `str.isprintable` for one character.
pub fn is_printable(c: char) -> bool {
    let code = u32::from(c);
    if code < 0x7f {
        return code >= 0x20;
    }
    !is_refused(code)
}

fn write_escape(code: u32, out: &mut String) {
    let written = if code <= 0xff {
        write!(out, "\\x{code:02x}")
    } else if code <= 0xffff {
        write!(out, "\\u{code:04x}")
    } else {
        write!(out, "\\U{code:08x}")
    };
    written.unwrap_or_else(|error| panic!("text into memory never fails: {error}"));
}
