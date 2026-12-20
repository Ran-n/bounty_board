/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:55:22.141484
+ Revised: 	2026/12/20 01:11:17.211628
*/

//! JSON as Python's `json` module reads and writes it, for the files and tokens the Python app made: `json.loads`
//! of bytes (the encoding found as Python finds it, lone surrogates let through, `NaN` and `Infinity` read, whole
//! numbers of any size, a repeated name's last value at its first place) and `json.dumps` with
//! `separators=(",", ":")` and `ensure_ascii`.
//!
//! `serde_json` can't stand in: it turns a whole number past 64 bits into a float, refuses `NaN` and lone
//! surrogates, and doesn't keep the order of an object's names.

mod decode;
mod dump;
mod repr;
mod value;

use bounty_board_core::python::repr::str_of;
use decode::decode;
pub(crate) use dump::{dumps, quoted};

/// The most digits Python turns into a whole number (`sys.get_int_max_str_digits`); a longer one is refused.
pub(crate) const MAX_INT_DIGITS: usize = 4300;
/// How deep lists and objects may nest (Python's recursion limit stops it near 1000).
const MAX_DEPTH: usize = 500;

/// A JSON value as `json.loads` gives it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    /// A whole number as Python writes it back: its digits, `-` before a negative one.
    Int(String),
    Float(f64),
    /// Text as UTF-16 units: Python's text may hold a lone surrogate.
    Text(Vec<u16>),
    List(Vec<Json>),
    /// The names in their first order, each with its last value.
    Object(Vec<(Vec<u16>, Json)>),
}

impl Json {
    /// The value under `name`, when this is an object that has one.
    pub(crate) fn get(&self, name: &str) -> Option<&Self> {
        let Self::Object(fields) = self else {
            return None;
        };
        let wanted: Vec<u16> = name.encode_utf16().collect();
        fields
            .iter()
            .find(|(key, _)| *key == wanted)
            .map(|(_, value)| value)
    }

    /// The text, when this is text without a lone surrogate.
    pub(crate) fn as_text(&self) -> Option<String> {
        match self {
            Self::Text(units) => String::from_utf16(units).ok(),
            _ => None,
        }
    }

    /// The object's fields as `serde_json` holds them, when this is an object (see `value`).
    pub(crate) fn as_object(&self) -> Option<serde_json::Map<String, serde_json::Value>> {
        match self {
            Self::Object(fields) => Some(value::object(fields)),
            _ => None,
        }
    }

    /// The value as Python's `str()` writes it (`None`, `True`, `5`, `1.5`, `inf`, `[1, 'a']`).
    pub(crate) fn python_str(&self) -> String {
        str_of(self)
    }
}

/// What `json.loads` reads from `raw`; why not when it refuses it.
pub(crate) fn loads(raw: &[u8]) -> Result<Json, String> {
    let units = decode(raw)?;
    let mut parser = Parser {
        units: &units,
        at: 0,
        depth: 0,
    };
    parser.skip_space();
    let value = parser.value()?;
    parser.skip_space();
    if parser.at != units.len() {
        return Err(parser.error("extra data"));
    }
    Ok(value)
}

struct Parser<'a> {
    units: &'a [u16],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn error(&self, what: &str) -> String {
        format!("{what} at {}", self.at)
    }

    fn peek(&self) -> Option<u16> {
        self.units.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(0x20 | 0x09 | 0x0A | 0x0D)) {
            self.at += 1;
        }
    }

    /// Takes `word` when it comes next.
    fn eat(&mut self, word: &str) -> bool {
        let wanted: Vec<u16> = word.encode_utf16().collect();
        let found = self.units[self.at..].starts_with(&wanted);
        if found {
            self.at += wanted.len();
        }
        found
    }

    fn value(&mut self) -> Result<Json, String> {
        match self.peek().and_then(|unit| char::from_u32(unit.into())) {
            Some('"') => self.text().map(Json::Text),
            Some('{') => self.nested(Self::object),
            Some('[') => self.nested(Self::list),
            _ => self.word().map_or_else(|| self.number(), Ok),
        }
    }

    /// `null`, `true`, `false`, `NaN`, `Infinity` or `-Infinity`, when one comes next.
    fn word(&mut self) -> Option<Json> {
        let words = [
            ("null", Json::Null),
            ("true", Json::Bool(true)),
            ("false", Json::Bool(false)),
            ("NaN", Json::Float(f64::NAN)),
            ("Infinity", Json::Float(f64::INFINITY)),
            ("-Infinity", Json::Float(f64::NEG_INFINITY)),
        ];
        words
            .into_iter()
            .find(|(word, _)| self.eat(word))
            .map(|(_, value)| value)
    }

    fn nested(&mut self, read: fn(&mut Self) -> Result<Json, String>) -> Result<Json, String> {
        if self.depth == MAX_DEPTH {
            return Err(self.error("nested too deep"));
        }
        self.depth += 1;
        self.at += 1;
        let value = read(self);
        self.depth -= 1;
        value
    }

    fn digits(&mut self) -> usize {
        let start = self.at;
        while self
            .peek()
            .is_some_and(|unit| (0x30..=0x39).contains(&unit))
        {
            self.at += 1;
        }
        self.at - start
    }

    /// `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][-+]?[0-9]+)?`, as Python's scanner reads it.
    fn number(&mut self) -> Result<Json, String> {
        let start = self.at;
        self.eat("-");
        if !self.eat("0") && (!matches!(self.peek(), Some(0x31..=0x39)) || self.digits() == 0) {
            return Err(self.error("expecting a value"));
        }
        let whole = self.at;
        let fraction = self.peek() == Some(0x2E)
            && self
                .units
                .get(self.at + 1)
                .is_some_and(|unit| (0x30..=0x39).contains(unit));
        if fraction {
            self.at += 1;
            self.digits();
        }
        let exponent = self.exponent();
        let text = String::from_utf16_lossy(&self.units[start..self.at]);
        if fraction || exponent {
            return text
                .parse()
                .map(Json::Float)
                .map_err(|error| error.to_string());
        }
        whole_number(&text, whole - start)
    }

    /// Takes an exponent when a whole one comes next.
    fn exponent(&mut self) -> bool {
        let start = self.at;
        if !matches!(self.peek(), Some(0x65 | 0x45)) {
            return false;
        }
        self.at += 1;
        if matches!(self.peek(), Some(0x2B | 0x2D)) {
            self.at += 1;
        }
        if self.digits() == 0 {
            self.at = start;
            return false;
        }
        true
    }

    fn text(&mut self) -> Result<Vec<u16>, String> {
        self.at += 1;
        let mut units = Vec::new();
        loop {
            match self.peek() {
                None => return Err(self.error("unterminated string")),
                Some(0x22) => {
                    self.at += 1;
                    return Ok(units);
                }
                Some(0x5C) => units.push(self.escape()?),
                Some(unit) if unit < 0x20 => return Err(self.error("invalid control character")),
                Some(unit) => {
                    units.push(unit);
                    self.at += 1;
                }
            }
        }
    }

    /// The unit a backslash escape stands for.
    fn escape(&mut self) -> Result<u16, String> {
        let escaped = self.units.get(self.at + 1).copied().unwrap_or_default();
        self.at += 2;
        let simple = match char::from_u32(escaped.into()).unwrap_or_default() {
            '"' => '"',
            '\\' => '\\',
            '/' => '/',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => return self.hex_unit(),
            _ => return Err(self.error("invalid \\escape")),
        };
        Ok(u16::try_from(u32::from(simple)).unwrap_or_default())
    }

    fn hex_unit(&mut self) -> Result<u16, String> {
        let digits = self.units.get(self.at..self.at + 4).unwrap_or_default();
        let text = String::from_utf16_lossy(digits);
        let unit = (digits.len() == 4 && text.chars().all(|digit| digit.is_ascii_hexdigit()))
            .then(|| u16::from_str_radix(&text, 16).ok())
            .flatten()
            .ok_or_else(|| self.error("invalid \\uXXXX escape"))?;
        self.at += 4;
        Ok(unit)
    }

    fn list(&mut self) -> Result<Json, String> {
        let mut items = Vec::new();
        self.skip_space();
        if self.eat("]") {
            return Ok(Json::List(items));
        }
        loop {
            self.skip_space();
            items.push(self.value()?);
            self.skip_space();
            if self.eat("]") {
                return Ok(Json::List(items));
            }
            if !self.eat(",") {
                return Err(self.error("expecting ',' delimiter"));
            }
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        let mut fields: Vec<(Vec<u16>, Json)> = Vec::new();
        self.skip_space();
        if self.eat("}") {
            return Ok(Json::Object(fields));
        }
        loop {
            let (name, value) = self.field()?;
            match fields.iter_mut().find(|(key, _)| *key == name) {
                Some(field) => field.1 = value,
                None => fields.push((name, value)),
            }
            self.skip_space();
            if self.eat("}") {
                return Ok(Json::Object(fields));
            }
            if !self.eat(",") {
                return Err(self.error("expecting ',' delimiter"));
            }
        }
    }

    fn field(&mut self) -> Result<(Vec<u16>, Json), String> {
        self.skip_space();
        if self.peek() != Some(0x22) {
            return Err(self.error("expecting a property name in double quotes"));
        }
        let name = self.text()?;
        self.skip_space();
        if !self.eat(":") {
            return Err(self.error("expecting ':' delimiter"));
        }
        self.skip_space();
        Ok((name, self.value()?))
    }
}

/// A whole number as Python writes it back (`-0` is `0`); `digits` of them past the sign.
fn whole_number(text: &str, digits: usize) -> Result<Json, String> {
    let digits = digits - usize::from(text.starts_with('-'));
    if digits > MAX_INT_DIGITS {
        return Err(format!(
            "a whole number of {digits} digits (more than {MAX_INT_DIGITS})"
        ));
    }
    Ok(Json::Int(if text == "-0" { "0" } else { text }.to_owned()))
}
