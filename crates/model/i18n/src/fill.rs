/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.052240
+ Revised: 	2026/12/15 10:34:29.223937
*/

//! Filling a text's `{name}` placeholders, as Python's `str.format` does with keyword values: `{{` and `}}`
//! are literal braces, and a placeholder without a value, or a stray brace, makes the whole text unfillable.

use crate::Value;

/// Why a text couldn't be filled.
#[derive(Debug, PartialEq, Eq)]
pub enum Unfilled {
    /// The text has `{name}` but no value of that name was given.
    Missing(String),
    /// A `{` without its `}`, or a lone `}`.
    StrayBrace,
}

impl std::fmt::Display for Unfilled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "no value for {{{name}}}"),
            Self::StrayBrace => f.write_str("a brace without its pair"),
        }
    }
}

/// `text` with every placeholder replaced by its value.
pub fn fill(text: &str, values: &[Value<'_>]) -> Result<String, Unfilled> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(after) = tail.strip_prefix("{{").or_else(|| tail.strip_prefix("}}")) {
            out.push_str(&tail[..1]);
            rest = after;
            continue;
        }
        if tail.starts_with('}') {
            return Err(Unfilled::StrayBrace);
        }
        let end = tail.find('}').ok_or(Unfilled::StrayBrace)?;
        let name = &tail[1..end];
        if name.contains('{') {
            return Err(Unfilled::StrayBrace);
        }
        let value = lookup(values, name).ok_or_else(|| Unfilled::Missing(name.to_owned()))?;
        out.push_str(&value.to_string());
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn lookup<'a>(values: &'a [Value<'a>], name: &str) -> Option<&'a dyn std::fmt::Display> {
    values
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| *value)
}

/// The placeholder names a text uses, in order (for checks and tests).
pub fn placeholders(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        let tail = &rest[at..];
        if let Some(after) = tail.strip_prefix("{{") {
            rest = after;
            continue;
        }
        let Some(end) = tail.find('}') else { break };
        names.push(tail[1..end].to_owned());
        rest = &tail[end + 1..];
    }
    names
}
