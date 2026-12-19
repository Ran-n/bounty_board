/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:07:32.124312
+ Revised: 	2026/12/15 19:09:10.467702
*/

//! Why an answer is no JSON, in Python's words: the `JSONDecodeError` of a text (`json_scan` finds where and why)
//! and the `UnicodeDecodeError` of bytes that are not UTF-8. The words reach the stored run error and the logs,
//! so a refused answer reads as it did in the Python app.

use crate::python_text::quoted;
use std::fmt;
use std::str::Utf8Error;

/// Python's `json.JSONDecodeError`: why a text is not JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonDecodeError(String);

impl JsonDecodeError {
    pub(crate) fn new(words: String) -> Self {
        Self(words)
    }

    /// Python's `repr()` of the error: `JSONDecodeError('Expecting value: line 1 column 1 (char 0)')`.
    pub fn repr(&self) -> String {
        format!("JSONDecodeError({})", quoted(&self.0))
    }
}

impl fmt::Display for JsonDecodeError {
    /// Python's `str()` of the error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for JsonDecodeError {}

/// Why an answer's bytes are no JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BytesRefused {
    /// Python's `UnicodeDecodeError`: the bytes are not UTF-8.
    Decode(String),
    /// The text is not JSON.
    Json(JsonDecodeError),
}

impl fmt::Display for BytesRefused {
    /// As Python's `f"{type(ex).__name__}: {ex}"` writes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decode(words) => write!(f, "UnicodeDecodeError: {words}"),
            Self::Json(refused) => write!(f, "JSONDecodeError: {refused}"),
        }
    }
}

impl std::error::Error for BytesRefused {}

/// Python's `str()` of the `UnicodeDecodeError` that decoding `bytes` as UTF-8 raises, from Rust's `error` of
/// them (both cut at the same bytes: the longest start of a sequence that could still be one).
pub(crate) fn utf8_error(bytes: &[u8], error: &Utf8Error) -> String {
    let start = error.valid_up_to();
    let (end, reason) = match error.error_len() {
        None => (bytes.len(), "unexpected end of data"),
        Some(1) if matches!(bytes[start], 0x80..=0xc1 | 0xf5..=0xff) => {
            (start + 1, "invalid start byte")
        }
        Some(len) => (start + len, "invalid continuation byte"),
    };
    let what = if end - start == 1 {
        format!("byte 0x{:02x} in position {start}", bytes[start])
    } else {
        format!("bytes in position {start}-{}", end - 1)
    };
    format!("'utf-8' codec can't decode {what}: {reason}")
}
