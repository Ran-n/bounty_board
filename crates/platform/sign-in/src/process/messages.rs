/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.203357
+ Revised: 	2026/12/16 03:56:14.018810
*/

//! The window's answers, one JSON object per line of its output.

use crate::TARGET;
use serde_json::{Map, Value};
use std::io::{BufRead, BufReader, Read};
use std::sync::mpsc::Sender;

/// The largest message the TCG+ window sends (a token or an error); the page reader allows a whole page.
pub const MAX_MESSAGE: usize = 64_000;

/// One message from a window: a JSON object.
pub type Message = Map<String, Value>;

/// Reads `output` line by line until it ends, sending each JSON object on to `messages`; a line over `limit` bytes,
/// one that isn't JSON and one that isn't an object are logged and passed over.
pub fn read_messages(output: impl Read, what: &str, limit: usize, messages: &Sender<Message>) {
    let mut output = BufReader::new(output);
    loop {
        let line = match read_line(&mut output, limit) {
            Ok(Line::End) => return,
            Ok(Line::TooLong) => {
                tracing::warn!(target: TARGET, "ignored a message over {limit} bytes from the {what}");
                continue;
            }
            Ok(Line::Text(line)) => line,
            Err(error) => {
                tracing::warn!(target: TARGET, "unreadable message from the {what}: {error}");
                return;
            }
        };
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice::<Value>(&line) {
            Ok(Value::Object(message)) => {
                if messages.send(message).is_err() {
                    tracing::debug!(target: TARGET, "the {what}'s answer came after the app stopped listening");
                }
            }
            Ok(other) => {
                let kind = json_kind(&other);
                tracing::warn!(target: TARGET, "ignored a message from the {what} that is {kind}, not an object");
            }
            Err(error) => {
                tracing::warn!(target: TARGET, "unreadable message from the {what}: {error}");
            }
        }
    }
}

/// One line of the output.
enum Line {
    Text(Vec<u8>),
    TooLong,
    End,
}

/// The next line, at most `limit` bytes (a longer one is read to its end and dropped).
fn read_line(output: &mut impl BufRead, limit: usize) -> std::io::Result<Line> {
    let mut line = Vec::new();
    let mut over = false;
    loop {
        let buffer = output.fill_buf()?;
        if buffer.is_empty() {
            return Ok(match (line.is_empty() && !over, over) {
                (true, _) => Line::End,
                (false, true) => Line::TooLong,
                (false, false) => Line::Text(line),
            });
        }
        let (part, done) = match buffer.iter().position(|b| *b == b'\n') {
            Some(at) => (&buffer[..at], at + 1),
            None => (buffer, buffer.len()),
        };
        let ended = done > part.len();
        if !over && line.len() + part.len() <= limit {
            line.extend_from_slice(part);
        } else {
            over = true;
            line.clear();
        }
        output.consume(done);
        if ended {
            return Ok(if over {
                Line::TooLong
            } else {
                Line::Text(line)
            });
        }
    }
}

/// What kind of JSON value `value` is, in words (`a list`).
pub(crate) fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}
