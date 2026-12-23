/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.214953
+ Revised: 	2026/12/23 15:00:12.498498
*/

//! One log line in the Python app's format:
//! `2026-12-15 09:05:00.123 [WARNING ] main bounty_board.window: message key=value`.

use std::fmt::Write as _;
use tracing::{
    Event, Level,
    field::{Field, Visit},
};

/// Python's name for a level, padded as `%(levelname)-8s` pads it.
pub fn level_name(level: Level) -> &'static str {
    match level {
        Level::ERROR => "ERROR   ",
        Level::WARN => "WARNING ",
        Level::INFO => "INFO    ",
        Level::DEBUG => "DEBUG   ",
        Level::TRACE => "TRACE   ",
    }
}

/// The time as the Python app writes it, local, to the millisecond.
pub fn timestamp(now: &jiff::ZonedDateTime) -> String {
    let millis = now.subsec_nanosecond() / 1_000_000;
    format!("{}.{millis:03}", now.strftime("%Y-%m-%d %H:%M:%S"))
}

/// The event's message followed by its other fields, as `key=value`.
pub fn message(event: &Event<'_>) -> String {
    let mut fields = Fields::default();
    event.record(&mut fields);
    fields.text
}

#[derive(Default)]
struct Fields {
    text: String,
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let rest = std::mem::take(&mut self.text);
            let _ = write!(self.text, "{value:?}{rest}");
        } else {
            let _ = write!(self.text, " {}={value:?}", field.name());
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.text.insert_str(0, value);
        } else {
            let _ = write!(self.text, " {}={value}", field.name());
        }
    }
}

/// The whole line, without its line end.
pub fn format(now: &jiff::ZonedDateTime, thread: &str, event: &Event<'_>) -> String {
    let target = event.metadata().target().replace("::", ".");
    let level = level_name(*event.metadata().level());
    format!(
        "{} [{level}] {thread} {target}: {}",
        timestamp(now),
        message(event)
    )
}

/// The user's home folder in a text, matched as the Python app's `HomeAsTilde` does: either slash, single or
/// doubled, any case.
pub struct Home {
    parts: Vec<String>,
}

impl Home {
    /// `None` for a home folder of one part, which would match too much.
    pub fn new(home: &std::path::Path) -> Option<Self> {
        let parts: Vec<String> = home
            .to_string_lossy()
            .split(['\\', '/'])
            .filter(|part| !part.is_empty())
            .map(|part| part.chars().flat_map(char::to_lowercase).collect())
            .collect();
        (parts.len() > 1).then_some(Self { parts })
    }

    /// `text` with every mention of the home folder written as `~`.
    pub fn tilde(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        while at < text.len() {
            match self.match_at(text, at) {
                Some(end) => {
                    out.push('~');
                    at = end;
                }
                None => {
                    let next = text[at..].chars().next().map_or(1, char::len_utf8);
                    out.push_str(&text[at..at + next]);
                    at += next;
                }
            }
        }
        out
    }

    /// Where a mention of the home folder starting at `at` ends, if one does.
    fn match_at(&self, text: &str, mut at: usize) -> Option<usize> {
        for (index, part) in self.parts.iter().enumerate() {
            if index > 0 {
                let separators = text[at..]
                    .bytes()
                    .take_while(|b| *b == b'\\' || *b == b'/')
                    .count();
                if separators == 0 {
                    return None;
                }
                at += separators;
            }
            at += starting_length(&text[at..], part)?;
        }
        Some(at)
    }
}

/// How many bytes of `text` are `lower` (in small letters) in any case, when it starts with it. Compared letter by
/// letter, since a letter's small form can take more bytes than the letter (`İ`).
fn starting_length(text: &str, lower: &str) -> Option<usize> {
    let mut wanted = lower.chars().peekable();
    let mut length = 0;
    for letter in text.chars() {
        if wanted.peek().is_none() {
            break;
        }
        if letter
            .to_lowercase()
            .any(|small| wanted.next() != Some(small))
        {
            return None;
        }
        length += letter.len_utf8();
    }
    wanted.peek().is_none().then_some(length)
}
