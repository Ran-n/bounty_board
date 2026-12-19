/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 00:39:06.660742
+ Revised: 	2026/12/16 00:48:14.337015
*/

//! Python's `repr()` of text and `str()` of JSON values (`python_text`); the goldens hold both to Python's own.

use crate::python_text::{is_printable, python_repr, python_str, quoted};
use proptest::prelude::*;
use serde_json::json;

#[test]
fn unit_text_picks_the_quote_python_picks() {
    assert_eq!(quoted("plain"), "'plain'");
    assert_eq!(quoted("it's"), "\"it's\"");
    assert_eq!(quoted("say \"it's\""), "'say \"it\\'s\"'");
    assert_eq!(quoted("a\"b"), "'a\"b'");
}

#[test]
fn unit_what_isnt_printable_is_escaped_by_its_code() {
    assert_eq!(quoted("\t\n\r\\"), "'\\t\\n\\r\\\\'");
    assert_eq!(quoted("\u{0}\u{7f}\u{a0}"), "'\\x00\\x7f\\xa0'");
    assert_eq!(quoted("\u{200b}"), "'\\u200b'");
    assert_eq!(quoted("\u{e0001}"), "'\\U000e0001'");
    assert_eq!(quoted("\u{e9}\u{1f600}"), "'\u{e9}\u{1f600}'");
    assert!(is_printable(' ') && !is_printable('\u{1f}') && is_printable('~'));
}

#[test]
fn unit_json_values_read_as_pythons_str() {
    assert_eq!(python_str(&json!("as it is")), "as it is");
    assert_eq!(python_str(&json!(null)), "None");
    assert_eq!(python_repr(&json!("text")), "'text'");
    assert_eq!(python_str(&json!(u64::MAX)), "18446744073709551615");
    assert_eq!(python_str(&json!(1e22)), "1e+22");
    assert_eq!(python_str(&json!({"a": [true, 0.5]})), "{'a': [True, 0.5]}");
}

proptest! {
    #[test]
    fn property_quoted_text_is_one_printable_line_in_matching_quotes(text in any::<String>()) {
        let written = quoted(&text);
        let quote = written.chars().next().unwrap();
        prop_assert!(quote == '\'' || quote == '"');
        prop_assert!(written.ends_with(quote) && written.chars().count() >= 2);
        prop_assert!(written.chars().all(is_printable), "{written:?}");
        let inner = &written[1..written.len() - 1];
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                prop_assert!(chars.next().is_some(), "a lone backslash in {written:?}");
            } else {
                prop_assert_ne!(c, quote, "an unescaped quote in {:?}", written);
            }
        }
    }
}
