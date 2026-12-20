/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:01.175056
+ Revised: 	2026/12/20 01:08:01.175056
*/

//! Any JSON value's truth, `int()` and `float()`, and Python's words for what can't be read (`python::values`).

use crate::python::json::{python_repr, python_str, read_json};
use crate::python::values::{Unreadable, by_text_key, python_float_of, python_int, truthy};
use serde_json::json;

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
