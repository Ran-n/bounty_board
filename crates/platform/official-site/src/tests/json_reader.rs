/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:49:05.105786
+ Revised: 	2026/12/15 15:51:24.702362
*/

//! The structured-data reader against Python's `json.loads`: what it reads and how, what it refuses, how deep
//! it goes, and the values written back as Python's `repr` writes them.

use crate::json_reader::{MAX_NESTING, loads};
use crate::python_json::{Json, float_repr};
use proptest::prelude::*;

fn read(text: &str) -> Json {
    loads(text).unwrap_or_else(|error| panic!("{text:?} unread: {error}"))
}

fn refusal(text: &str) -> &'static str {
    match loads(text) {
        Ok(value) => panic!("{text:?} read as {value:?}"),
        Err(error) => error.what,
    }
}

fn text(value: &str) -> Json {
    Json::Text(value.to_owned())
}

#[test]
fn unit_nan_and_the_infinities_are_floats() {
    assert!(matches!(read("NaN"), Json::Float(value) if value.is_nan()));
    assert_eq!(read("Infinity"), Json::Float(f64::INFINITY));
    assert_eq!(read("-Infinity"), Json::Float(f64::NEG_INFINITY));
    assert_eq!(read("1e400"), Json::Float(f64::INFINITY));
    assert_eq!(read("-1E+400"), Json::Float(f64::NEG_INFINITY));
}

#[test]
fn unit_integers_keep_every_digit_up_to_pythons_limit() {
    let big = "123456789012345678901234567890123456789012";
    assert_eq!(read(big), Json::Int(big.to_owned()));
    assert_eq!(read(&format!("-{big}")), Json::Int(format!("-{big}")));
    assert_eq!(read("-0"), Json::Int("0".to_owned()));
    assert_eq!(read(&"7".repeat(4300)), Json::Int("7".repeat(4300)));
    assert_eq!(
        refusal(&"7".repeat(4301)),
        "Exceeds the limit (4300 digits) for integer string conversion"
    );
    assert_eq!(read("-0.0"), Json::Float(-0.0));
    assert_eq!(read("1.5e-7"), Json::Float(1.5e-7));
    assert_eq!(read("2E3"), Json::Float(2000.0));
}

#[test]
fn unit_strings_read_their_escapes() {
    assert_eq!(
        read(r#""a\"b\\c\/d\be\ff\ng\rh\ti""#),
        text("a\"b\\c/d\u{8}e\u{c}f\ng\rh\ti")
    );
    assert_eq!(read(r#""\u20ac \u00e9""#), text("\u{20ac} \u{e9}"));
    assert_eq!(read(r#""\ud83d\ude00""#), text("\u{1f600}"));
    assert_eq!(read(r#""\uD83D\uDE00!""#), text("\u{1f600}!"));
    assert_eq!(read("\"caf\u{e9} \u{1f600}\""), text("caf\u{e9} \u{1f600}"));
}

/// Python keeps a lone surrogate as it is; a Rust string can't hold one, so it becomes U+FFFD.
#[test]
fn unit_a_lone_surrogate_becomes_the_replacement_character() {
    assert_eq!(read(r#""\ud800x""#), text("\u{fffd}x"));
    assert_eq!(read(r#""\udc00""#), text("\u{fffd}"));
    assert_eq!(read(r#""\ud800\u0041""#), text("\u{fffd}A"));
    assert_eq!(read(r#""\ud800\ud800""#), text("\u{fffd}\u{fffd}"));
}

#[test]
fn unit_containers_keep_their_order_and_a_repeated_key_its_first_place_and_last_value() {
    assert_eq!(
        read(" \t\r\n{ \"b\" : [ 1 , 2 ] , \"a\" : {}, \"b\": [], \"c\": [ ] } \n"),
        Json::Object(vec![
            ("b".to_owned(), Json::List(Vec::new())),
            ("a".to_owned(), Json::Object(Vec::new())),
            ("c".to_owned(), Json::List(Vec::new())),
        ])
    );
    assert_eq!(
        read("[null,true,false,\"x\",[{}]]"),
        Json::List(vec![
            Json::Null,
            Json::Bool(true),
            Json::Bool(false),
            text("x"),
            Json::List(vec![Json::Object(Vec::new())]),
        ])
    );
}

#[test]
fn unit_numbers_and_containers_python_refuses_are_refused() {
    for (block, why) in [
        ("", "Expecting value"),
        ("[1,]", "Expecting value"),
        (
            "{\"a\":1,}",
            "Expecting property name enclosed in double quotes",
        ),
        ("{1:2}", "Expecting property name enclosed in double quotes"),
        ("{\"a\" 1}", "Expecting ':' delimiter"),
        ("[1 2]", "Expecting ',' delimiter"),
        ("{\"a\":1 \"b\":2}", "Expecting ',' delimiter"),
        ("01", "Extra data"),
        ("1.", "Extra data"),
        ("1e", "Extra data"),
        ("1e+", "Extra data"),
        ("+1", "Expecting value"),
        (".5", "Expecting value"),
        ("-", "Expecting value"),
        ("-NaN", "Expecting value"),
        ("nan", "Expecting value"),
        ("infinity", "Expecting value"),
        ("nul", "Expecting value"),
        ("Infinityx", "Extra data"),
        ("\u{c}1", "Expecting value"),
        ("\u{feff}1", "Expecting value"),
        ("1 2", "Extra data"),
    ] {
        assert_eq!(refusal(block), why, "{block:?}");
    }
}

#[test]
fn unit_strings_python_refuses_are_refused() {
    for (block, why) in [
        ("\"a\u{1}\"", "Invalid control character"),
        ("\"a\tb\"", "Invalid control character"),
        ("\"abc", "Unterminated string"),
        ("\"a\\", "Invalid \\escape"),
        ("\"a\\x\"", "Invalid \\escape"),
        ("\"\\u12\"", "Invalid \\uXXXX escape"),
        ("\"\\u+123\"", "Invalid \\uXXXX escape"),
        ("\"\\u00\u{e9}0\"", "Invalid \\uXXXX escape"),
        ("\"\\ud800\\uzzzz\"", "Invalid \\uXXXX escape"),
        ("[", "Expecting value"),
        ("{", "Expecting property name enclosed in double quotes"),
        ("{\"a\":", "Expecting value"),
        ("[1", "Expecting ',' delimiter"),
    ] {
        assert_eq!(refusal(block), why, "{block:?}");
    }
}

#[test]
fn unit_containers_nest_as_deep_as_pythons_reader_and_no_deeper() {
    let deepest = format!("{}{}", "[".repeat(MAX_NESTING), "]".repeat(MAX_NESTING));
    assert!(matches!(read(&deepest), Json::List(_)));
    let objects = format!(
        "{}1{}",
        "{\"a\":".repeat(MAX_NESTING),
        "}".repeat(MAX_NESTING)
    );
    assert!(matches!(read(&objects), Json::Object(_)));
    let deeper = format!(
        "{}{}",
        "[".repeat(MAX_NESTING + 1),
        "]".repeat(MAX_NESTING + 1)
    );
    assert_eq!(refusal(&deeper), "Nested too deep");
    let error = loads(&deeper).err().map(|error| error.to_string());
    assert_eq!(error.as_deref(), Some("Nested too deep at byte 2997"));
    assert_eq!(refusal(&"[".repeat(100_000)), "Nested too deep");
}

#[test]
fn unit_values_are_written_as_python_writes_them() {
    let value = read(concat!(
        r#"[null, true, false, -0, 12345678901234567890123, 1.0, -0.0, 1e16, 1e-5, 0.0001, NaN, Infinity, "#,
        r#"-Infinity, "it's", "say \"hi\" it's", "a\\b\t\n\u0001\u007f\u00a0\u00ad\u00e9\u200b\u0378", "#,
        r#""\ud83d\ude00\udb40\udc01", {"k": [], "q'": {}}]"#
    ));
    assert_eq!(
        value.python_str(),
        concat!(
            "[None, True, False, 0, 12345678901234567890123, 1.0, -0.0, 1e+16, 1e-05, 0.0001, nan, inf, -inf, ",
            r#""it's", 'say "hi" it\'s', 'a\\b\t\n\x01\x7f\xa0\xad\u00e9\u200b\u0378', "#,
            "'\u{1f600}\\U000e0001', {'k': [], \"q'\": {}}]"
        )
        .replace("\\u00e9", "\u{e9}")
    );
    assert_eq!(text("plain").python_str(), "plain");
    assert_eq!(read("[1]").get("a"), None);
}

#[test]
fn unit_truth_follows_python() {
    for (block, truth) in [
        ("0", false),
        ("-0", false),
        ("7", true),
        ("0.0", false),
        ("NaN", true),
        ("\"\"", false),
        ("null", false),
        ("[]", false),
        ("{}", false),
        ("[0]", true),
    ] {
        assert_eq!(read(block).truthy(), truth, "{block}");
    }
}

#[test]
fn unit_floats_far_from_one_are_written_in_scientific_notation() {
    assert_eq!(float_repr(1.5e-7), "1.5e-07");
    assert_eq!(float_repr(-2.5e300), "-2.5e+300");
    assert_eq!(float_repr(123.456), "123.456");
    assert_eq!(float_repr(1e15), "1000000000000000.0");
    assert_eq!(float_repr(f64::NEG_INFINITY), "-inf");
}

/// Ordinary JSON, as `serde_json` writes it.
fn ordinary() -> impl Strategy<Value = serde_json::Value> {
    let leaf = prop_oneof![
        Just(serde_json::Value::Null),
        any::<bool>().prop_map(serde_json::Value::Bool),
        any::<i64>().prop_map(serde_json::Value::from),
        any::<u64>().prop_map(serde_json::Value::from),
        (-1e300..1e300f64).prop_map(serde_json::Value::from),
        any::<String>().prop_map(serde_json::Value::String),
    ];
    leaf.prop_recursive(4, 32, 6, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..6).prop_map(serde_json::Value::Array),
            prop::collection::vec((any::<String>(), inner), 0..6)
                .prop_map(|entries| serde_json::Value::Object(entries.into_iter().collect())),
        ]
    })
}

/// `value` as this reader should read it (serde_json's maps sort their keys: so does this).
fn expected(value: &serde_json::Value) -> Json {
    match value {
        serde_json::Value::Null => Json::Null,
        serde_json::Value::Bool(value) => Json::Bool(*value),
        serde_json::Value::Number(number) if number.is_f64() => {
            Json::Float(number.as_f64().unwrap_or(f64::NAN))
        }
        serde_json::Value::Number(number) => Json::Int(number.to_string()),
        serde_json::Value::String(value) => Json::Text(value.clone()),
        serde_json::Value::Array(items) => Json::List(items.iter().map(expected).collect()),
        serde_json::Value::Object(entries) => Json::Object(
            entries
                .iter()
                .map(|(key, value)| (key.clone(), expected(value)))
                .collect(),
        ),
    }
}

proptest! {
    #[test]
    fn property_ordinary_json_reads_as_serde_json_reads_it(value in ordinary()) {
        let written = serde_json::to_string(&value).unwrap_or_default();
        prop_assert_eq!(loads(&written), Ok(expected(&value)));
        let spaced = serde_json::to_string_pretty(&value).unwrap_or_default();
        prop_assert_eq!(loads(&spaced), Ok(expected(&value)));
    }

    /// Where serde_json (strict JSON) reads a text, this reads it too, and refuses what it refuses: the two only
    /// part on what Python adds to JSON (`NaN`, `Infinity`, lone surrogates, more nesting), which this alphabet
    /// can't spell.
    #[test]
    fn property_strict_json_is_read_and_refused_as_serde_json_does(block in r#"[\[\]{}:," 1a\\u0-]{0,40}"#) {
        let strict = serde_json::from_str::<serde_json::Value>(&block);
        prop_assert_eq!(loads(&block).is_ok(), strict.is_ok(), "{:?}", block);
    }
}
