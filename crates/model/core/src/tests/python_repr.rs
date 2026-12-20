/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 00:39:06.660742
+ Revised: 	2026/12/20 01:59:01.496162
*/

//! Python's `repr()` of text and `str()` of JSON values (`python::repr`); the goldens of the
//! crates that use it hold both to Python's own.

use crate::python::repr::{
    Pythonic, Text, View, float_json, float_repr, is_printable, quoted, repr_of, str_of, texts_repr,
};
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

/// The whole table against Python 3.12: `sum(not chr(c).isprintable() for c in range(sys.maxunicode + 1) if not
/// 0xD800 <= c <= 0xDFFF)`, and characters at the ends of its runs.
#[test]
fn unit_every_character_is_printable_or_not_as_in_python() {
    let refused = ('\0'..=char::MAX).filter(|&c| !is_printable(c)).count();
    assert_eq!(refused, 963066);
    for (first, last) in [
        ('\u{7f}', '\u{a0}'),
        ('\u{378}', '\u{379}'),
        ('\u{2fa1e}', '\u{2ffff}'),
    ] {
        assert!(!is_printable(first) && !is_printable(last));
        let after = char::from_u32(u32::from(last) + 1).expect("a character");
        let before = char::from_u32(u32::from(first) - 1).expect("a character");
        assert!(is_printable(before) && is_printable(after), "{first:?}");
    }
    assert!(!is_printable('\u{ad}') && is_printable('\u{ac}') && is_printable('\u{ae}'));
    assert!(!is_printable(char::MAX));
}

#[test]
fn unit_json_values_read_as_pythons_str() {
    assert_eq!(str_of(&json!("as it is")), "as it is");
    assert_eq!(str_of(&json!(null)), "None");
    assert_eq!(repr_of(&json!("text")), "'text'");
    assert_eq!(str_of(&json!(u64::MAX)), "18446744073709551615");
    assert_eq!(str_of(&json!(1e22)), "1e+22");
    assert_eq!(str_of(&json!({"a": [true, 0.5]})), "{'a': [True, 0.5]}");
}

#[test]
fn unit_floats_far_from_one_are_written_in_scientific_notation() {
    for (number, written) in [
        (1.5e-7, "1.5e-07"),
        (-2.5e300, "-2.5e+300"),
        (123.456, "123.456"),
        (1e15, "1000000000000000.0"),
        (1e16, "1e+16"),
        (0.0001, "0.0001"),
        (-0.0, "-0.0"),
        (f64::NAN, "nan"),
        (f64::INFINITY, "inf"),
        (f64::NEG_INFINITY, "-inf"),
    ] {
        assert_eq!(float_repr(number), written);
    }
}

#[test]
fn unit_json_dumps_names_the_floats_json_cant_hold() {
    for (number, written) in [
        (f64::NAN, "NaN"),
        (f64::INFINITY, "Infinity"),
        (f64::NEG_INFINITY, "-Infinity"),
        (1e16, "1e+16"),
    ] {
        assert_eq!(float_json(number), written);
    }
}

#[test]
fn unit_a_list_is_written_as_pythons_repr() {
    let texts = ["a", "b's", "c\"'d\n"].map(str::to_owned);
    assert_eq!(texts_repr(&texts), r#"['a', "b's", 'c"\'d\n']"#);
    assert_eq!(texts_repr(&[]), "[]");
}

/// A tree of one text with a lone surrogate, which only Python's text holds.
#[derive(Clone, Copy)]
struct Lone<'a>(&'a [u16]);

impl<'a> Pythonic<'a> for Lone<'a> {
    fn view(self) -> View<'a, Self> {
        View::Text(Text::Units(self.0))
    }
}

#[test]
fn unit_a_lone_surrogate_is_escaped_in_a_repr_and_replaced_in_a_str() {
    let units = [0x61, 0xd800, 0xd83d, 0xde00, 0x200b];
    assert_eq!(repr_of(Lone(&units)), "'a\\ud800\u{1f600}\\u200b'");
    assert_eq!(str_of(Lone(&units)), "a\u{fffd}\u{1f600}\u{200b}");
}

#[test]
fn unit_a_text_that_looks_like_a_marked_number_stays_text() {
    // only `python::json`'s own forms read its marks
    let text = json!(format!("{}nan", crate::python::json::MARK));
    assert_eq!(repr_of(&text), "'\\ufdd0nan'");
    assert_eq!(crate::python::json::python_repr(&text), "nan");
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
