/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.177945
+ Revised: 	2026/12/15 20:49:51.177945
*/

//! Reading a forge's answer as the Python app read it: values written as Python's `str()` writes them, and the
//! type names its errors give.

use crate::answer::{field, items, kind, text};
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
        assert_eq!(text(&value), written, "{value}");
    }
}

#[test]
fn unit_json_values_have_pythons_type_names() {
    let cases = [
        (Value::Null, "NoneType"),
        (json!(true), "bool"),
        (json!(1.5), "float"),
        (json!(2), "int"),
        (json!("x"), "str"),
        (json!([]), "list"),
        (json!({}), "dict"),
    ];
    for (value, name) in cases {
        assert_eq!(kind(&value), name, "{value}");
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
