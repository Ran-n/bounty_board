/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:01.076839
+ Revised: 	2026/12/20 01:08:01.076839
*/

//! Python's `json.loads` (`python::json`): the numbers only it reads, text that only looks like them, and every
//! refusal in its words. The goldens that hold it to Python's own output are `platform/tcg-plus`'s
//! (`goldens/json_numbers.json`, `goldens/json_errors.json`) and `platform/geocode`'s.

use crate::python::json::{
    MARK, Special, as_text, python_str, read_json, read_json_bytes, special,
};
use crate::python::values::type_name;
use proptest::prelude::*;
use serde_json::{Value, json};

#[test]
fn unit_marked_numbers_read_as_numbers() {
    let value = read_json(r#"[NaN, Infinity, -Infinity, 1e400, -1e400, 1e-400, 7, -7, 18446744073709551615, 18446744073709551616, -9223372036854775809, "NaN", "x\"NaN"]"#)
        .expect("Python's JSON");
    let items = value.as_array().expect("a list");
    let specials: Vec<Option<String>> =
        items.iter().map(|v| special(v).map(|s| s.repr())).collect();
    let want = [
        Some("nan"),
        Some("inf"),
        Some("-inf"),
        Some("inf"),
        Some("-inf"),
        None,
        None,
        None,
        None,
        Some("18446744073709551616"),
        Some("-9223372036854775809"),
        None,
        None,
    ];
    assert_eq!(specials, want.map(|w| w.map(str::to_owned)));
    assert_eq!(items[5], json!(0.0));
    assert_eq!(items[8], json!(u64::MAX));
    assert_eq!(as_text(&items[11]), Some("NaN"));
    assert_eq!(as_text(&items[12]), Some("x\"NaN"));
    assert_eq!(as_text(&items[0]), None);
    assert_eq!(as_text(&items[6]), None);
    assert_eq!(type_name(&items[0]), "'float'");
    assert_eq!(type_name(&items[9]), "'int'");
    assert_eq!(Special::Int("5").type_name(), "'int'");
}

#[test]
fn unit_text_that_only_looks_marked_stays_text() {
    for text in [
        format!("{MARK}"),
        format!("{MARK}5"),
        format!("{MARK}-"),
        format!("{MARK}x"),
        format!("{MARK}1.5"),
    ] {
        let value = Value::String(text.clone());
        assert_eq!(special(&value), None, "{text:?}");
        assert_eq!(python_str(&value), text);
    }
    assert_eq!(special(&json!(5)), None);
}

#[test]
fn unit_json_python_refuses_stays_refused() {
    for text in [
        "NaNa",
        "Inf",
        "-",
        "01",
        "1.",
        "1e",
        "[1, -]",
        "\"open",
        "nan",
        "{\"a\": Infinityx}",
        "- 1",
    ] {
        assert!(read_json(text).is_err(), "{text}");
    }
    for (text, want) in [
        ("1.5e3", json!(1500.0)),
        ("-0", json!(0)),
        ("[-0, -0.0]", json!([0, -0.0])),
        ("[1E+2]", json!([100.0])),
        ("\"\\\\\"", json!("\\")),
    ] {
        assert_eq!(read_json(text).expect("JSON"), want, "{text}");
    }
}

#[test]
fn unit_the_decode_error_reads_as_pythons_repr() {
    let refused = read_json(r#"{"a""#).expect_err("not JSON");
    assert_eq!(
        refused.repr(),
        r#"JSONDecodeError("Expecting ':' delimiter: line 1 column 5 (char 4)")"#
    );
    let refused = read_json("").expect_err("not JSON");
    assert_eq!(
        refused.repr(),
        "JSONDecodeError('Expecting value: line 1 column 1 (char 0)')"
    );
    assert_eq!(
        refused.to_string(),
        "Expecting value: line 1 column 1 (char 0)"
    );
}

#[test]
fn unit_bytes_drop_one_byte_order_mark() {
    // Python's json.loads of bytes decodes them as utf-8-sig; a text with the mark is refused as one
    assert_eq!(read_json_bytes(b"\xef\xbb\xbf[1]"), Ok(json!([1])));
    assert_eq!(
        read_json_bytes(b"\xef\xbb\xbf\xef\xbb\xbf[1]")
            .expect_err("a second mark")
            .to_string(),
        "JSONDecodeError: Expecting value: line 1 column 1 (char 0)"
    );
    assert_eq!(
        read_json("\u{feff}[1]")
            .expect_err("a text with the mark")
            .to_string(),
        "Unexpected UTF-8 BOM (decode using utf-8-sig): line 1 column 1 (char 0)"
    );
}

#[test]
fn unit_what_only_python_reads_keeps_serde_jsons_words() {
    // a lone surrogate escape, which Python reads and a Rust string can't hold, and nesting deeper than Python's
    // own limit, where it stops with a RecursionError: Python has no decode error's words for either
    for text in [r#""\ud800""#.to_owned(), "[".repeat(1000)] {
        let serde = serde_json::from_str::<Value>(&text).expect_err("serde_json refuses it");
        let refused = read_json(&text).expect_err("refused");
        assert_eq!(refused.to_string(), serde.to_string(), "{text}");
    }
}

/// JSON text of any value, with the numbers only Python reads and strings of any characters.
fn any_json() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        Just("null".to_owned()),
        Just("NaN".to_owned()),
        Just("Infinity".to_owned()),
        Just("-Infinity".to_owned()),
        "-?[1-9][0-9]{0,40}",
        "-?[0-9]\\.[0-9]{1,5}[eE][-+]?[0-9]{1,4}",
        any::<String>().prop_map(|s| Value::String(s).to_string()),
    ];
    leaf.prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..4)
                .prop_map(|v| format!("[{}]", v.join(", "))),
            proptest::collection::vec((any::<String>(), inner), 0..4).prop_map(|v| {
                let items: Vec<String> = v
                    .into_iter()
                    .map(|(k, v)| format!("{}: {v}", Value::String(k)))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }),
        ]
    })
}

proptest! {
    #[test]
    fn property_python_json_always_reads(text in any_json()) {
        let value = read_json(&text);
        prop_assert!(value.is_ok(), "{text}: {value:?}");
    }

    #[test]
    fn property_strings_read_back_unchanged(raw in any::<String>()) {
        let value = read_json(&Value::String(raw.clone()).to_string()).expect("a string");
        prop_assert_eq!(value, Value::String(raw));
    }

    #[test]
    fn property_any_text_is_read_or_refused_with_a_position(text in any::<String>()) {
        if let Err(refused) = read_json(&text) {
            let words = refused.to_string();
            prop_assert!(words.ends_with(')'), "{}", words);
        }
    }

    #[test]
    fn property_a_cut_answer_is_refused_in_pythons_words(cut in 0usize..60) {
        let whole = r#"{"success": {"event": {"id": 5, "title": "Ñ 😀", "fee": -1.5e3, "flags": [true, null]}}}"#;
        let text: String = whole.chars().take(cut).collect();
        let refused = read_json(&text).expect_err("cut short");
        prop_assert!(refused.to_string().contains(" (char "), "{}", refused);
    }
}
