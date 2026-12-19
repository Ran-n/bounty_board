/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 18:50:33.052156
+ Revised: 	2026/12/15 19:09:10.435321
*/

//! Where and why Python's `json.loads` refuses a text: `Expecting value: line 1 column 1 (char 0)`.
//!
//! This is Python 3.12's C scanner (`Modules/_json.c`) and `json.decoder`, walked again over the text only once
//! serde_json has refused it: the same checks in the same order, positions counted in characters (code points)
//! as Python counts them. It finds no error where Python reads the text (a lone `\ud800` escape, which a Rust
//! string can't hold; nesting past serde_json's 128 levels): [`python_error`] is then `None`.

/// The deepest nesting this walk follows; Python stops near its own limit (1000 calls) with a `RecursionError`.
const MAX_DEPTH: usize = 900;

/// What `json.loads` was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Given {
    /// A `str`: one starting with a byte order mark is refused as such.
    Text,
    /// Bytes, decoded first (a leading byte order mark dropped): a further mark is only a character no value
    /// starts with.
    Bytes,
}

/// Python's `str()` of the `JSONDecodeError` that `json.loads` raises for `text`; `None` when Python reads it.
pub fn python_error(text: &str, given: Given) -> Option<String> {
    let scan = Scan {
        s: text.chars().collect(),
        given,
    };
    let (msg, pos) = match scan.document() {
        Ok(()) | Err(Fail::TooDeep) => return None,
        Err(Fail::Stop(pos)) => ("Expecting value", pos),
        Err(Fail::Error(msg, pos)) => (msg, pos),
    };
    let before = &scan.s[..pos];
    let line = before.iter().filter(|c| **c == '\n').count() + 1;
    let column = before
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(pos + 1, |newline| pos - newline);
    Some(format!("{msg}: line {line} column {column} (char {pos})"))
}

/// Why the walk stopped.
#[derive(Debug, PartialEq, Eq)]
enum Fail {
    /// Python's `StopIteration`: no value starts at this position ("Expecting value" there).
    Stop(usize),
    /// A `JSONDecodeError`: its message and position.
    Error(&'static str, usize),
    /// Nested too deep to follow.
    TooDeep,
}

type Step = Result<usize, Fail>;

struct Scan {
    s: Vec<char>,
    given: Given,
}

impl Scan {
    /// `json.loads`: no byte order mark, one value between optional whitespace.
    fn document(&self) -> Result<(), Fail> {
        if self.given == Given::Text && self.s.first() == Some(&'\u{feff}') {
            return Err(Fail::Error(
                "Unexpected UTF-8 BOM (decode using utf-8-sig)",
                0,
            ));
        }
        let end = self.value(self.whitespace(0), 0)?;
        let end = self.whitespace(end);
        if end == self.s.len() {
            Ok(())
        } else {
            Err(Fail::Error("Extra data", end))
        }
    }

    fn at(&self, idx: usize) -> Option<char> {
        self.s.get(idx).copied()
    }

    fn whitespace(&self, mut idx: usize) -> usize {
        while matches!(self.at(idx), Some(' ' | '\t' | '\n' | '\r')) {
            idx += 1;
        }
        idx
    }

    /// `scan_once`: the value at `idx`, and where it ends.
    fn value(&self, idx: usize, depth: usize) -> Step {
        if depth > MAX_DEPTH {
            return Err(Fail::TooDeep);
        }
        match self.at(idx) {
            None => Err(Fail::Stop(idx)),
            Some('"') => self.string(idx + 1),
            Some('{') => self.object(idx + 1, depth + 1),
            Some('[') => self.array(idx + 1, depth + 1),
            Some(_) => self.named(idx).map_or_else(|| self.number(idx), Ok),
        }
    }

    /// `null`, `true`, `false`, `NaN`, `Infinity` or `-Infinity` at `idx`: where it ends.
    fn named(&self, idx: usize) -> Option<usize> {
        ["null", "true", "false", "NaN", "Infinity", "-Infinity"]
            .iter()
            .map(|word| word.chars().collect::<Vec<char>>())
            .find(|word| self.s.get(idx..idx + word.len()) == Some(word.as_slice()))
            .map(|word| idx + word.len())
    }

    fn digits(&self, mut idx: usize) -> usize {
        while self.at(idx).is_some_and(|c| c.is_ascii_digit()) {
            idx += 1;
        }
        idx
    }

    /// `_match_number_unicode`: a number at `idx` (a fraction and an exponent only when digits follow).
    fn number(&self, start: usize) -> Step {
        let mut idx = start + usize::from(self.at(start) == Some('-'));
        idx = match self.at(idx) {
            Some('1'..='9') => self.digits(idx + 1),
            Some('0') => idx + 1,
            _ => return Err(Fail::Stop(start)),
        };
        if self.at(idx) == Some('.') && self.at(idx + 1).is_some_and(|c| c.is_ascii_digit()) {
            idx = self.digits(idx + 2);
        }
        if matches!(self.at(idx), Some('e' | 'E')) {
            let signed = idx + 1 + usize::from(matches!(self.at(idx + 1), Some('-' | '+')));
            let end = self.digits(signed);
            if end > signed {
                idx = end;
            }
        }
        Ok(idx)
    }

    /// `scanstring`: the string whose first character is at `end` (just after its quote).
    fn string(&self, mut end: usize) -> Step {
        let begin = end - 1;
        loop {
            let next = self.s[end.min(self.s.len())..]
                .iter()
                .position(|c| matches!(c, '"' | '\\' | '\0'..='\u{1f}'))
                .map_or(self.s.len(), |at| end + at);
            match self.at(next) {
                None => return Err(Fail::Error("Unterminated string starting at", begin)),
                Some('"') => return Ok(next + 1),
                Some('\\') => end = self.escape(next + 1, begin)?,
                Some(_) => return Err(Fail::Error("Invalid control character at", next)),
            }
        }
    }

    /// The escape whose letter is at `next` (just after its backslash): where the string goes on.
    fn escape(&self, next: usize, begin: usize) -> Step {
        match self.at(next) {
            None => Err(Fail::Error("Unterminated string starting at", begin)),
            Some('u') => self.unicode_escape(next + 1),
            Some('"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't') => Ok(next + 1),
            Some(_) => Err(Fail::Error("Invalid \\escape", next - 1)),
        }
    }

    /// A `\uXXXX` escape whose digits start at `next`, and a low surrogate's escape after a high one.
    fn unicode_escape(&self, next: usize) -> Step {
        let end = next + 4;
        if end >= self.s.len() {
            return Err(Fail::Error("Invalid \\uXXXX escape", next - 1));
        }
        let unit = self.hex(next)?;
        let paired = (0xd800..=0xdbff).contains(&unit)
            && end + 6 < self.s.len()
            && self.at(end) == Some('\\')
            && self.at(end + 1) == Some('u');
        if !paired {
            return Ok(end);
        }
        let low = self.hex(end + 2)?;
        Ok(if (0xdc00..=0xdfff).contains(&low) {
            end + 6
        } else {
            end
        })
    }

    /// The four hex digits at `idx`.
    fn hex(&self, idx: usize) -> Result<u32, Fail> {
        self.s[idx..idx + 4]
            .iter()
            .try_fold(0, |unit, c| c.to_digit(16).map(|digit| unit * 16 + digit))
            .ok_or(Fail::Error("Invalid \\uXXXX escape", idx - 1))
    }

    /// `_parse_object_unicode`: the object whose inside starts at `idx`.
    fn object(&self, idx: usize, depth: usize) -> Step {
        let mut idx = self.whitespace(idx);
        if self.at(idx) == Some('}') {
            return Ok(idx + 1);
        }
        loop {
            if self.at(idx) != Some('"') {
                return Err(Fail::Error(
                    "Expecting property name enclosed in double quotes",
                    idx,
                ));
            }
            idx = self.whitespace(self.string(idx + 1)?);
            if self.at(idx) != Some(':') {
                return Err(Fail::Error("Expecting ':' delimiter", idx));
            }
            idx = self.whitespace(self.value(self.whitespace(idx + 1), depth)?);
            match self.at(idx) {
                Some('}') => return Ok(idx + 1),
                Some(',') => idx = self.whitespace(idx + 1),
                _ => return Err(Fail::Error("Expecting ',' delimiter", idx)),
            }
        }
    }

    /// `_parse_array_unicode`: the array whose inside starts at `idx`.
    fn array(&self, idx: usize, depth: usize) -> Step {
        let mut idx = self.whitespace(idx);
        if self.at(idx) == Some(']') {
            return Ok(idx + 1);
        }
        loop {
            idx = self.whitespace(self.value(idx, depth)?);
            match self.at(idx) {
                Some(']') => return Ok(idx + 1),
                Some(',') => idx = self.whitespace(idx + 1),
                _ => return Err(Fail::Error("Expecting ',' delimiter", idx)),
            }
        }
    }
}
