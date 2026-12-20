/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.177945
+ Revised: 	2026/12/20 01:59:01.588394
*/

//! Reading a forge's answer as the Python app read it: values written as Python's `str()` writes them, and the
//! type names its errors give.

use crate::answer::{field, items, json as read};
use bounty_board_core::python::json::python_str;
use serde_json::{Value, json};

#[test]
fn unit_values_are_written_as_python_writes_them() {
    let cases = [
        (json!("v1.0.0"), "v1.0.0"),
        (Value::Null, "None"),
        (json!(true), "True"),
        (json!(false), "False"),
        (json!(17), "17"),
        (json!(1.5), "1.5"),
    ];
    for (value, written) in cases {
        assert_eq!(python_str(&value), written, "{value}");
    }
}

#[test]
fn unit_a_field_of_what_isnt_a_mapping_is_pythons_type_error() {
    assert_eq!(field(&json!({"a": 1}), "a"), Ok(&json!(1)));
    assert_eq!(field(&json!({}), "a"), Err("KeyError: 'a'".to_owned()));
    let list = field(&json!([1]), "a").unwrap_err();
    assert_eq!(
        list,
        "TypeError: list indices must be integers or slices, not str"
    );
    assert_eq!(
        field(&json!(true), "a").unwrap_err(),
        "TypeError: 'bool' object is not subscriptable"
    );
    assert_eq!(
        field(&json!("hello"), "a").unwrap_err(),
        "TypeError: string indices must be integers, not 'str'"
    );
}

/// `serde_json`'s words and type names stood here, not Python's.
#[test]
fn regression_an_answer_that_isnt_json_is_refused_in_pythons_words() {
    for (body, words) in [
        (
            b"<html>".as_slice(),
            "JSONDecodeError: Expecting value: line 1 column 1 (char 0)",
        ),
        (
            b"{\"tag_name\": }",
            "JSONDecodeError: Expecting value: line 1 column 14 (char 13)",
        ),
        (
            b"\"\xff\"",
            "UnicodeDecodeError: 'utf-8' codec can't decode byte 0xff in position 1: invalid start byte",
        ),
    ] {
        assert_eq!(read(body), Err(words.to_owned()));
    }
    let nan = read(b"NaN").expect("Python reads it");
    assert_eq!(python_str(&nan), "nan");
    assert_eq!(
        items(Some(&nan)).unwrap_err(),
        "TypeError: 'float' object is not iterable"
    );
}

#[test]
fn unit_list_like_fields_iterate_as_python_iterates_them() {
    assert_eq!(items(Some(&json!([1, 2]))).unwrap().len(), 2);
    for empty in [
        None,
        Some(json!(null)),
        Some(json!(false)),
        Some(json!({"a": 1})),
        Some(json!("ab")),
        Some(json!(0)),
    ] {
        assert_eq!(items(empty.as_ref()), Ok(Vec::new()), "{empty:?}");
    }
    assert_eq!(
        items(Some(&json!(3))).unwrap_err(),
        "TypeError: 'int' object is not iterable"
    );
    assert_eq!(
        items(Some(&json!(true))).unwrap_err(),
        "TypeError: 'bool' object is not iterable"
    );
}
