/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:00.771709
+ Revised: 	2026/12/15 15:20:00.771709
*/

//! HTML to plain text, shared by every reader of web pages (the official site, the organizers' ticket pages),
//! read as Python's `html.unescape` and `str.splitlines` read them.

use bounty_board_core::text::strip;
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// Scripts, styles, noscript blocks, templates and comments: markup a visitor never reads.
pub static HIDDEN_MARKUP: &str = r"(?is)<script\b.*?</script\s*>|<style\b.*?</style\s*>|<noscript\b.*?</noscript\s*>|<template\b.*?</template\s*>|<!--.*?-->";

static HIDDEN: LazyLock<Regex> = LazyLock::new(|| compiled(HIDDEN_MARKUP));
static BREAK: LazyLock<Regex> = LazyLock::new(|| compiled(r"(?i)<br\s*/?>|</(?:p|dd|dt|li|div)>"));
static TAG: LazyLock<Regex> = LazyLock::new(|| compiled(r"<[^>]+>"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| compiled("[ \t\u{a0}]+"));
static CHARREF: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"&(#[0-9]+;?|#[xX][0-9a-fA-F]+;?|[^\t\n\x0C <&#;]{1,32};?)"));

/// Zero-width characters the site scatters in its text.
const INVISIBLE: [char; 4] = ['\u{200b}', '\u{200c}', '\u{200d}', '\u{feff}'];

pub(crate) fn compiled(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|error| panic!("bad pattern {pattern}: {error}"))
}

/// An HTML fragment as plain text: one line per `<br>` or block, spaces collapsed, empty lines dropped.
pub fn text_of(fragment: &str) -> String {
    let broken = BREAK.replace_all(fragment, "\n");
    let untagged = TAG.replace_all(&broken, " ");
    let text: String = unescape(&untagged)
        .chars()
        .filter(|c| !INVISIBLE.contains(c))
        .collect();
    splitlines(&text)
        .into_iter()
        .map(|line| strip(&SPACES.replace_all(line, " ")).to_owned())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The page without its hidden markup ([`HIDDEN_MARKUP`]), each block replaced by `with`.
pub fn without_hidden(page: &str, with: &str) -> String {
    HIDDEN.replace_all(page, with).into_owned()
}

/// The text a visitor would read: as [`text_of`], without scripts, styles, templates and comments.
pub fn visible_text(page: &str) -> String {
    text_of(&without_hidden(page, " "))
}

/// The lines of `text` as Python's `str.splitlines` cuts them: at `\n`, `\r`, `\r\n`, `\v`, `\f`, `\x1c`–`\x1e`,
/// `\x85`, ` ` and ` `; a break at the very end makes no empty last line.
pub fn splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if !is_line_break(c) {
            continue;
        }
        lines.push(&text[start..at]);
        start = at + c.len_utf8();
        if c == '\r' && chars.peek().is_some_and(|(_, next)| *next == '\n') {
            chars.next();
            start += 1;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r'
            | '\x0b'
            | '\x0c'
            | '\x1c'
            | '\x1d'
            | '\x1e'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// Character references replaced as Python's `html.unescape` does (HTML5's named references, legacy ones without
/// a semicolon included; numeric ones with Windows-1252's C1 mapping; invalid code points dropped).
pub fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    CHARREF
        .replace_all(text, |found: &Captures<'_>| reference(&found[1]))
        .into_owned()
}

fn reference(name: &str) -> String {
    match name.strip_prefix('#') {
        Some(number) => numeric(number),
        None => named(name),
    }
}

fn numeric(number: &str) -> String {
    let digits = number.trim_end_matches(';');
    let parsed = match digits.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => digits.parse(),
    };
    let code = parsed.unwrap_or(u32::MAX); // too many digits: past the last code point
    if let Some((_, replaced)) = INVALID_CHARREFS.iter().find(|(from, _)| *from == code) {
        return replaced.to_string();
    }
    match char::from_u32(code) {
        None => '\u{fffd}'.to_string(), // a surrogate, or past 0x10FFFF
        Some(_) if is_invalid_codepoint(code) => String::new(),
        Some(c) => c.to_string(),
    }
}

fn named(name: &str) -> String {
    if let Some(value) = entity(name) {
        return value;
    }
    // the longest name the standard knows, at least two characters
    let ends: Vec<usize> = name.char_indices().map(|(at, _)| at).skip(2).collect();
    for end in ends.into_iter().rev() {
        if let Some(value) = entity(&name[..end]) {
            return value + &name[end..];
        }
    }
    format!("&{name}")
}

fn entity(name: &str) -> Option<String> {
    let key = format!("&{name}");
    htmlize::ENTITIES
        .get(key.as_bytes())
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
}

/// Python's `html._invalid_charrefs`: what a numeric reference to these code points becomes.
const INVALID_CHARREFS: [(u32, char); 34] = [
    (0x00, '\u{fffd}'),
    (0x0d, '\r'),
    (0x80, '\u{20ac}'),
    (0x81, '\u{81}'),
    (0x82, '\u{201a}'),
    (0x83, '\u{192}'),
    (0x84, '\u{201e}'),
    (0x85, '\u{2026}'),
    (0x86, '\u{2020}'),
    (0x87, '\u{2021}'),
    (0x88, '\u{2c6}'),
    (0x89, '\u{2030}'),
    (0x8a, '\u{160}'),
    (0x8b, '\u{2039}'),
    (0x8c, '\u{152}'),
    (0x8d, '\u{8d}'),
    (0x8e, '\u{17d}'),
    (0x8f, '\u{8f}'),
    (0x90, '\u{90}'),
    (0x91, '\u{2018}'),
    (0x92, '\u{2019}'),
    (0x93, '\u{201c}'),
    (0x94, '\u{201d}'),
    (0x95, '\u{2022}'),
    (0x96, '\u{2013}'),
    (0x97, '\u{2014}'),
    (0x98, '\u{2dc}'),
    (0x99, '\u{2122}'),
    (0x9a, '\u{161}'),
    (0x9b, '\u{203a}'),
    (0x9c, '\u{153}'),
    (0x9d, '\u{9d}'),
    (0x9e, '\u{17e}'),
    (0x9f, '\u{178}'),
];

/// Python's `html._invalid_codepoints`: controls, C1 controls and noncharacters, which a reference drops.
fn is_invalid_codepoint(code: u32) -> bool {
    matches!(code, 0x1..=0x8 | 0xb | 0xe..=0x1f | 0x7f..=0x9f | 0xfdd0..=0xfdef)
        || (code & 0xfffe == 0xfffe && code <= 0x10ffff)
}
