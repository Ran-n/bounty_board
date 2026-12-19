/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.470302
+ Revised: 	2026/12/15 19:09:10.774606
*/

//! `tests/adapters/tcg_plus/test_details.py`, its cases on the text and number helpers, and the helpers' own
//! cases (Python's `str()`, truthiness, `int()` and `float()` of JSON values, the ISO reader).

use crate::isoformat::from_iso_format;
use crate::json::read_json;
use crate::page::paragraphs;
use crate::python_text::{key_words, python_repr, python_str};
use crate::values::{
    LAST_INSTANT, Unreadable, by_text_key, moment, python_float_of, python_int, truthy,
    whole_number,
};
use proptest::prelude::*;
use serde_json::{Value, json};

#[test]
fn test_paragraphs() {
    let cases = [
        (json!(null), ""),
        (json!(""), ""),
        (json!("  one   line  "), "one line"),
        (json!("a\r\nb"), "a\nb"),
        (json!("a\n\n\n\n b"), "a\n\nb"),
        (json!("\n\na\n\n"), "a"),
    ];
    for (raw, text) in cases {
        assert_eq!(paragraphs(Some(&raw)), text, "{raw}");
    }
    assert_eq!(paragraphs(None), "");
}

proptest! {
    #[test]
    fn property_paragraphs_never_leave_long_gaps_or_edge_space(raw in any::<String>()) {
        let text = paragraphs(Some(&Value::String(raw)));
        prop_assert!(!text.contains("\n\n\n"));
        prop_assert_eq!(bounty_board_core::text::strip(&text), text.as_str());
        for line in text.split('\n') {
            prop_assert_eq!(bounty_board_core::text::single_spaced(line), line);
        }
    }

    #[test]
    fn property_whole_number_keeps_any_integer(n in any::<i64>()) {
        // Python: whole_number(n) == whole_number(str(n)) == n, as a JSON number and as text
        let number = read_json(&n.to_string()).expect("a JSON number");
        prop_assert_eq!(whole_number(Some(&number)), Ok(n));
        prop_assert_eq!(whole_number(Some(&json!(n.to_string()))), Ok(n));
        prop_assert_eq!(whole_number(Some(&json!(n))), Ok(n));
    }

    #[test]
    fn property_whole_number_holds_integers_past_an_i64_at_its_ends(digits in "-?[1-9][0-9]{18,400}") {
        // Python keeps any integer; the Rust app holds counts in an i64, so one past it is its nearest end, as a
        // JSON number and as text alike (docs/design-decisions.md, "Integers past 64 bits", 2026-12-15)
        let want = match digits.parse::<i64>() {
            Ok(fits) => fits,
            Err(_) if digits.starts_with('-') => i64::MIN,
            Err(_) => i64::MAX,
        };
        let number = read_json(&digits).expect("a JSON number");
        prop_assert_eq!(whole_number(Some(&number)), Ok(want));
        prop_assert_eq!(whole_number(Some(&json!(digits))), Ok(want));
    }
}

#[test]
fn test_key_words() {
    for (key, words) in [
        ("alreadyApplied", "already applied"),
        ("already_applied", "already applied"),
        ("placeName", "place name"),
    ] {
        assert_eq!(key_words(key), words);
    }
}

#[test]
fn test_whole_number() {
    for (value, number) in [
        (json!(3), 3),
        (json!("12"), 12),
        (json!(null), 0),
        (json!("x"), 0),
        (json!([]), 0),
    ] {
        assert_eq!(whole_number(Some(&value)), Ok(number), "{value}");
    }
    assert_eq!(whole_number(None), Ok(0));
}

#[test]
fn unit_values_read_as_python_reads_them() {
    assert_eq!(
        python_str(
            &json!({"k": ["a", "b'c", "d\"e", "f'g\"h", "\n\r\t\\\u{1}"], "n": null, "t": true})
        ),
        r#"{'k': ['a', "b'c", 'd"e', 'f\'g"h', '\n\r\t\\\x01'], 'n': None, 't': True}"#
    );
    assert_eq!(python_repr(&json!(false)), "False");
    assert_eq!(python_repr(&json!(1.5)), "1.5");
    assert_eq!(python_repr(&json!(u64::MAX)), u64::MAX.to_string());
    assert!(
        !truthy(&json!(0.0)) && truthy(&json!(-1)) && !truthy(&json!({})) && truthy(&json!([0]))
    );
    assert_eq!(python_int(&json!(-2.9)), Ok(-2));
    assert_eq!(python_int(&json!(true)), Ok(1));
    assert!(matches!(
        python_int(&json!(1e300)),
        Err(Unreadable::Overflow(_))
    ));
    assert!(matches!(
        python_int(&json!(u64::MAX)),
        Err(Unreadable::Overflow(_))
    ));
    assert!(matches!(python_int(&json!({})), Err(Unreadable::Type(_))));
    assert_eq!(python_float_of(&json!(false)), Ok(0.0));
    assert!(matches!(
        python_float_of(&json!([1])),
        Err(Unreadable::Type(_))
    ));
    assert_eq!(
        Unreadable::Overflow("x".to_owned()).to_string(),
        "OverflowError('x')"
    );
}

#[test]
fn unit_errors_read_as_python_writes_them() {
    // repr() inside the TCG+ layout errors, and "{type}: {str}" in the geocoder's
    assert_eq!(Unreadable::key("id").to_string(), "KeyError('id')");
    assert_eq!(Unreadable::key("id").name_and_text(), "KeyError: 'id'");
    assert_eq!(Unreadable::Key("0".to_owned()).to_string(), "KeyError(0)");
    assert_eq!(
        Unreadable::Key("0".to_owned()).name_and_text(),
        "KeyError: 0"
    );
    let no_get = Unreadable::Attribute("'str' object has no attribute 'get'".to_owned());
    assert_eq!(
        no_get.to_string(),
        r#"AttributeError("'str' object has no attribute 'get'")"#
    );
    assert_eq!(
        no_get.name_and_text(),
        "AttributeError: 'str' object has no attribute 'get'"
    );
    assert_eq!(
        Unreadable::Value("x".to_owned()).name_and_text(),
        "ValueError: x"
    );
}

#[test]
fn unit_a_key_read_from_what_is_not_an_object_is_pythons_type_error() {
    for (value, words) in [
        (
            json!([]),
            "list indices must be integers or slices, not str",
        ),
        (json!("ab"), "string indices must be integers, not 'str'"),
        (json!(5), "'int' object is not subscriptable"),
        (json!(1.5), "'float' object is not subscriptable"),
        (json!(null), "'NoneType' object is not subscriptable"),
        (json!(true), "'bool' object is not subscriptable"),
        (
            read_json("NaN").expect("Python's NaN"),
            "'float' object is not subscriptable",
        ),
    ] {
        assert_eq!(
            by_text_key(&value),
            Unreadable::Type(words.to_owned()),
            "{value}"
        );
    }
}

#[test]
fn unit_iso_times_python_reads_past_jiffs_range_are_held_at_its_end() {
    assert!(
        from_iso_format("9999-12-31T23:59:59").is_some(),
        "Python reads it"
    );
    let past = moment(Some(&json!("9999-12-31T23:59:59")));
    assert_eq!(past, Ok(Some(LAST_INSTANT)));
    assert!(from_iso_format("2026-09-18T14:00:00+99:00").is_none());
    assert!(
        from_iso_format("2026-09-18\u{10000}14:00").is_some(),
        "a four-byte separator"
    );
}
