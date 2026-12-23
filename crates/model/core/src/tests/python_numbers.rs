/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.825445
+ Revised: 	2026/12/20 01:12:20.263395
*/

//! Python's `int()` and `float()` of a string (`python::numbers`), case by case as Python 3.12 reads them.

use crate::python::numbers::{WholeNumber, parse_float, parse_int, parse_whole};
use proptest::prelude::*;

#[test]
fn unit_int_reads_what_python_reads() {
    let cases = [
        ("7", Some(7)),
        (" 7 ", Some(7)),
        ("\u{3000}7\n", Some(7)),
        ("+4", Some(4)),
        ("-12", Some(-12)),
        ("007", Some(7)),
        ("1_000", Some(1000)),
        ("٣", Some(3)),
        ("１２", Some(12)),
        ("1__0", None),
        ("_1", None),
        ("1_", None),
        ("+-1", None),
        ("", None),
        ("+", None),
        ("1.0", None),
        ("1e3", None),
        ("x", None),
        ("é", None),
        ("9223372036854775807", Some(i64::MAX)),
        ("-9223372036854775808", Some(i64::MIN)),
        ("9223372036854775808", None),
        ("99999999999999999999999999999999999999999", None),
    ];
    for (text, number) in cases {
        assert_eq!(parse_int(text), number, "{text:?}");
    }
}

#[test]
fn unit_a_whole_number_past_an_i64_is_read_as_the_nearest_one() {
    let cases = [
        ("7", Some(WholeNumber::Fits(7))),
        ("-9223372036854775808", Some(WholeNumber::Fits(i64::MIN))),
        ("9223372036854775808", Some(WholeNumber::Past(i64::MAX))),
        ("-9223372036854775809", Some(WholeNumber::Past(i64::MIN))),
        (
            " 99_999999999999999999999999999999999999999 ",
            Some(WholeNumber::Past(i64::MAX)),
        ),
        (
            "-99999999999999999999999999999999999999999",
            Some(WholeNumber::Past(i64::MIN)),
        ),
        ("1.0", None),
        ("", None),
    ];
    for (text, whole) in cases {
        assert_eq!(parse_whole(text), whole, "{text:?}");
    }
    assert_eq!(WholeNumber::Past(i64::MAX).nearest(), i64::MAX);
    assert_eq!(WholeNumber::Fits(-3).nearest(), -3);
}

#[test]
fn unit_float_reads_what_python_reads() {
    let cases = [
        ("42.2406", Some(42.2406)),
        (" -8.72 ", Some(-8.72)),
        ("1_0.5", Some(10.5)),
        ("1e1_0", Some(1e10)),
        (".5", Some(0.5)),
        ("5.", Some(5.0)),
        ("+1E-2", Some(0.01)),
        ("٣.5", Some(3.5)),
        ("inf", Some(f64::INFINITY)),
        ("-Infinity", Some(f64::NEG_INFINITY)),
        ("1__0", None),
        ("1_.5", None),
        ("1._5", None),
        ("--1", None),
        ("+-1", None),
        (".", None),
        ("e5", None),
        ("1,5", None),
        ("north", None),
        ("0x10", None),
        ("", None),
    ];
    for (text, number) in cases {
        assert_eq!(parse_float(text), number, "{text:?}");
    }
    assert!(parse_float(" NaN ").is_some_and(f64::is_nan));
    assert!(parse_float("-nan").is_some_and(f64::is_nan));
}

proptest! {
    #[test]
    fn property_any_integer_reads_back(n: i64) {
        prop_assert_eq!(parse_int(&n.to_string()), Some(n));
        prop_assert_eq!(parse_int(&format!(" {n}\t")), Some(n));
    }

    #[test]
    fn property_a_number_past_an_i64_is_the_nearest_one_on_its_side(n: i128) {
        let expected = i64::try_from(n).map_or(
            WholeNumber::Past(if n < 0 { i64::MIN } else { i64::MAX }),
            WholeNumber::Fits,
        );
        prop_assert_eq!(parse_whole(&n.to_string()), Some(expected));
    }

    #[test]
    fn property_any_finite_float_reads_back(x in proptest::num::f64::NORMAL | proptest::num::f64::ZERO) {
        prop_assert_eq!(parse_float(&x.to_string()), Some(x));
        prop_assert_eq!(parse_float(&format!("{x:e}")), Some(x));
    }
}
