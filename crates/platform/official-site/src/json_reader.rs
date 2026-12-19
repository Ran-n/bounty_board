/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:49:05.046050
+ Revised: 	2026/12/15 15:49:05.046050
*/

//! Python's `json.loads` (3.12, strict), for the structured data of ticket pages: what it reads this reads the
//! same, and what it refuses this refuses.
//!
//! - `NaN`, `Infinity` and `-Infinity` are floats; a float too big for one is infinite (`1e400`).
//! - Integers keep every digit; one of more than 4300 digits is refused (Python's `int` conversion limit).
//! - Strings refuse raw control characters; `\uXXXX` escapes join surrogate pairs. A lone surrogate, which a
//!   Rust string can't hold, becomes U+FFFD (Python keeps it as it is).
//! - Containers nest at most [`MAX_NESTING`] deep: Python's C reader raises `RecursionError` past that.
//!
//! The reader keeps its open containers on a stack of its own, so a deep block never deepens the call stack.

use crate::python_json::Json;

/// The deepest Python 3.12 reads containers: `json.loads` of 2997 nested lists works, of 2998 raises
/// `RecursionError` (measured with `offer_lines` called from a script's top level; a deeper caller lowers it).
pub(crate) const MAX_NESTING: usize = 2997;
/// The most digits Python's `int()` converts (`sys.get_int_max_str_digits()`).
const MAX_INT_DIGITS: usize = 4300;
const WORDS: [(&str, Json); 6] = [
    ("null", Json::Null),
    ("true", Json::Bool(true)),
    ("false", Json::Bool(false)),
    ("NaN", Json::Float(f64::NAN)),
    ("Infinity", Json::Float(f64::INFINITY)),
    ("-Infinity", Json::Float(f64::NEG_INFINITY)),
];

/// Why a block isn't JSON Python reads, and the byte it was found at.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{what} at byte {at}")]
pub(crate) struct JsonError {
    pub(crate) what: &'static str,
    pub(crate) at: usize,
}

/// `text` read as Python's `json.loads` reads it.
pub(crate) fn loads(text: &str) -> Result<Json, JsonError> {
    let mut reader = Reader {
        text,
        at: 0,
        open: Vec::new(),
    };
    reader.skip_space();
    let value = reader.document()?;
    reader.skip_space();
    if reader.at < text.len() {
        return Err(reader.error("Extra data"));
    }
    Ok(value)
}

/// A container being read: a list's items so far, or an object's entries and the key whose value comes next.
enum Open {
    List(Vec<Json>),
    Object(Vec<(String, Json)>, String),
}

/// What a value finished inside a container leads to: the container goes on, or it is closed.
enum Step {
    More(Open),
    Closed(Json),
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    open: Vec<Open>,
}

impl Reader<'_> {
    fn error(&self, what: &'static str) -> JsonError {
        JsonError { what, at: self.at }
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    /// Steps over `byte` when it comes next.
    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.at += usize::from(found);
        found
    }

    /// JSON's whitespace only: space, tab, line feed and carriage return.
    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    /// The value starting here, with every container it opens read to its end.
    fn document(&mut self) -> Result<Json, JsonError> {
        let mut value = self.next_value()?;
        while let Some(open) = self.open.pop() {
            value = match self.after(open, value)? {
                Step::Closed(closed) => closed,
                Step::More(open) => {
                    self.open.push(open);
                    self.next_value()?
                }
            };
        }
        Ok(value)
    }

    /// The next whole value: containers are opened until one is empty or a scalar comes.
    fn next_value(&mut self) -> Result<Json, JsonError> {
        loop {
            if let Some(value) = self.value()? {
                return Ok(value);
            }
        }
    }

    /// The value starting here when it is whole at once; `None` when it opened a container with something in it.
    fn value(&mut self) -> Result<Option<Json>, JsonError> {
        match self.peek() {
            Some(b'[') => self.open_list(),
            Some(b'{') => self.open_object(),
            Some(b'"') => {
                self.at += 1;
                self.string().map(|text| Some(Json::Text(text)))
            }
            _ => self.scalar().map(Some),
        }
    }

    /// Steps into a container (its opening byte and the space after it).
    fn enter(&mut self) -> Result<(), JsonError> {
        if self.open.len() >= MAX_NESTING {
            return Err(self.error("Nested too deep"));
        }
        self.at += 1;
        self.skip_space();
        Ok(())
    }

    fn open_list(&mut self) -> Result<Option<Json>, JsonError> {
        self.enter()?;
        if self.eat(b']') {
            return Ok(Some(Json::List(Vec::new())));
        }
        self.open.push(Open::List(Vec::new()));
        Ok(None)
    }

    fn open_object(&mut self) -> Result<Option<Json>, JsonError> {
        self.enter()?;
        if self.eat(b'}') {
            return Ok(Some(Json::Object(Vec::new())));
        }
        let key = self.key()?;
        self.open.push(Open::Object(Vec::new(), key));
        Ok(None)
    }

    /// `"key"` and its `:`, leaving the reader at the value.
    fn key(&mut self) -> Result<String, JsonError> {
        if !self.eat(b'"') {
            return Err(self.error("Expecting property name enclosed in double quotes"));
        }
        let key = self.string()?;
        self.skip_space();
        if !self.eat(b':') {
            return Err(self.error("Expecting ':' delimiter"));
        }
        self.skip_space();
        Ok(key)
    }

    /// `value` put in `open`, and what follows it there: a comma and more, or the container's end.
    fn after(&mut self, open: Open, value: Json) -> Result<Step, JsonError> {
        self.skip_space();
        match open {
            Open::List(mut items) => {
                items.push(value);
                if self.eat(b']') {
                    return Ok(Step::Closed(Json::List(items)));
                }
                self.comma()?;
                Ok(Step::More(Open::List(items)))
            }
            Open::Object(mut entries, key) => {
                insert(&mut entries, key, value);
                if self.eat(b'}') {
                    return Ok(Step::Closed(Json::Object(entries)));
                }
                self.comma()?;
                let key = self.key()?;
                Ok(Step::More(Open::Object(entries, key)))
            }
        }
    }

    fn comma(&mut self) -> Result<(), JsonError> {
        if !self.eat(b',') {
            return Err(self.error("Expecting ',' delimiter"));
        }
        self.skip_space();
        Ok(())
    }

    /// `null`, `true`, `false`, `NaN`, `Infinity`, `-Infinity` or a number.
    fn scalar(&mut self) -> Result<Json, JsonError> {
        let rest = &self.text[self.at..];
        if let Some((word, value)) = WORDS.iter().find(|(word, _)| rest.starts_with(word)) {
            self.at += word.len();
            return Ok(value.clone());
        }
        self.number()
    }

    /// `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][-+]?[0-9]+)?`: an integer without a fraction or exponent, else a float.
    fn number(&mut self) -> Result<Json, JsonError> {
        let (start, bytes) = (self.at, self.text.as_bytes());
        let mut end = start + usize::from(bytes.get(start) == Some(&b'-'));
        end = match bytes.get(end) {
            Some(b'0') => end + 1,
            Some(b'1'..=b'9') => digits_end(bytes, end),
            _ => return Err(self.error("Expecting value")),
        };
        let whole = end;
        if bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
            end = digits_end(bytes, end + 1);
        }
        end = exponent_end(bytes, end);
        self.at = end;
        let number = &self.text[start..end];
        if end == whole {
            return self.integer(number);
        }
        let parsed = number.parse::<f64>();
        parsed.map(Json::Float).map_err(|_| self.error("Bad float"))
    }

    fn integer(&self, number: &str) -> Result<Json, JsonError> {
        let digits = number.trim_start_matches('-');
        if digits.len() > MAX_INT_DIGITS {
            return Err(self.error("Exceeds the limit (4300 digits) for integer string conversion"));
        }
        let written = if digits == "0" { digits } else { number };
        Ok(Json::Int(written.to_owned()))
    }

    /// A string's text, from after its opening quote to after its closing one.
    fn string(&mut self) -> Result<String, JsonError> {
        let mut text = String::new();
        loop {
            let rest = &self.text[self.at..];
            let plain = rest
                .find(|c: char| c == '"' || c == '\\' || c < ' ')
                .unwrap_or(rest.len());
            text.push_str(&rest[..plain]);
            self.at += plain;
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(text);
                }
                Some(b'\\') => self.escape(&mut text)?,
                Some(_) => return Err(self.error("Invalid control character")),
                None => return Err(self.error("Unterminated string")),
            }
        }
    }

    /// One backslash escape, added to `text`.
    fn escape(&mut self, text: &mut String) -> Result<(), JsonError> {
        let code = self.text.as_bytes().get(self.at + 1).copied();
        let c = match code {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => return self.unicode(text),
            _ => return Err(self.error("Invalid \\escape")),
        };
        self.at += 2;
        text.push(c);
        Ok(())
    }

    /// A `\uXXXX` escape (with the low half of a surrogate pair when one follows the high half).
    fn unicode(&mut self, text: &mut String) -> Result<(), JsonError> {
        let high = self.hex4(self.at + 2)?;
        self.at += 6;
        let mut code = high;
        if (0xd800..0xdc00).contains(&high) && self.text[self.at..].starts_with("\\u") {
            let low = self.hex4(self.at + 2)?;
            if (0xdc00..0xe000).contains(&low) {
                code = 0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00);
                self.at += 6;
            }
        }
        text.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
        Ok(())
    }

    /// The four hex digits at byte `at`.
    fn hex4(&self, at: usize) -> Result<u32, JsonError> {
        let hex = self.text.get(at..at + 4).unwrap_or_default();
        if hex.len() != 4 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(self.error("Invalid \\uXXXX escape"));
        }
        u32::from_str_radix(hex, 16).map_err(|_| self.error("Invalid \\uXXXX escape"))
    }
}

/// A key given twice keeps its first place and takes its last value (a Python `dict`).
fn insert(entries: &mut Vec<(String, Json)>, key: String, value: Json) {
    match entries.iter_mut().find(|(known, _)| *known == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key, value)),
    }
}

/// Where the run of ASCII digits starting at `start` ends.
fn digits_end(bytes: &[u8], start: usize) -> usize {
    start
        + bytes[start..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
}

/// Where an exponent starting at `end` ends: `end` itself when there is no whole one (`1e` is the integer 1).
fn exponent_end(bytes: &[u8], end: usize) -> usize {
    if !matches!(bytes.get(end), Some(b'e' | b'E')) {
        return end;
    }
    let digits = end + 1 + usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
    if bytes.get(digits).is_some_and(u8::is_ascii_digit) {
        digits_end(bytes, digits)
    } else {
        end
    }
}
