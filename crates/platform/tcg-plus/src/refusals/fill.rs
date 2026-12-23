/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.554074
+ Revised: 	2026/12/20 01:12:04.657072
*/

//! TCG+'s placeholders filled from the values it sends beside a code.

use super::Values;
use bounty_board_core::python::json::python_str;

/// TCG+'s `{{ name }}` placeholders from `values` by name, its `%s` ones in order; a placeholder without a value
/// reads "…".
pub fn fill(text: &str, values: &Values) -> String {
    let named = fill_names(text, values);
    let mut ordered = values.iter().map(|(_, value)| python_str(value));
    let mut out = String::with_capacity(named.len());
    let mut parts = named.split("%s");
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        out.push_str(&ordered.next().unwrap_or_else(|| "…".to_owned()));
        out.push_str(part);
    }
    out
}

/// Each `{{ name }}` (spaces optional, `name` made of word characters) replaced by its value.
fn fill_names(text: &str, values: &Values) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("{{") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        match placeholder(after) {
            Some((name, used)) => {
                out.push_str(&value_named(values, name));
                rest = &after[used..];
            }
            None => {
                out.push('{');
                rest = &rest[at + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The name of the placeholder `text` starts (after its `{{`) and the length up to its `}}`; `None` when it is
/// not one.
fn placeholder(text: &str) -> Option<(&str, usize)> {
    let start = text.len() - text.trim_start().len();
    let named = &text[start..];
    let name_length = named.find(|c: char| !is_word(c)).unwrap_or(named.len());
    let name = &named[..name_length];
    let tail = &named[name_length..];
    let closing = tail.len() - tail.trim_start().len();
    let close = tail[closing..].starts_with("}}");
    (!name.is_empty() && close).then_some((name, start + name_length + closing + 2))
}

/// A character of Python's `\w`.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn value_named(values: &Values, name: &str) -> String {
    values
        .iter()
        .find(|(key, _)| key == name)
        .map_or_else(|| "…".to_owned(), |(_, value)| python_str(value))
}
