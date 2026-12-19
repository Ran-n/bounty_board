/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 18:55:22.146290
+ Revised: 	2026/12/15 19:09:10.835386
*/

//! The texts Python's `json.loads` refuses, refused in its words (`goldens/json_errors.json`): the decode error
//! itself, and what the event page reader and the event search make of it and of answers that are JSON but not
//! an object.

use super::Answers;
use super::goldens::{cases, golden};
use crate::details::TcgPlusEventDetails;
use crate::json::{read_json, read_json_bytes};
use crate::source::TcgPlusEvents;
use bounty_board_core::failures::SourceError;
use proptest::prelude::*;
use serde_json::Value;
use std::sync::Arc;
use std::time::Instant;

const JSON_ERRORS: &str = include_str!("../../goldens/json_errors.json");

fn text(case: &Value) -> &str {
    case["text"].as_str().expect("a text")
}

/// Python's layout error for the case (`None`: it read the answer), against Rust's outcome.
fn same_layout<T: std::fmt::Debug>(case: &Value, got: Result<T, SourceError>) {
    match (case["error"].as_str(), got) {
        (None, Ok(_)) => {}
        (Some(want), Err(SourceError::Layout(got))) => assert_eq!(got, want, "{case}"),
        (want, got) => panic!("{case}: Python {want:?}, Rust {got:?}"),
    }
}

#[test]
fn golden_json_python_refuses_is_refused_in_its_words() {
    let golden = golden(JSON_ERRORS);
    for case in cases(&golden, "decode") {
        match (case["error"].as_str(), read_json(text(case))) {
            (None, Ok(_)) => {}
            (Some(want), Err(got)) => assert_eq!(got.to_string(), want, "{case}"),
            (want, got) => panic!("{case}: Python {want:?}, Rust {got:?}"),
        }
    }
}

#[test]
fn golden_odd_answers_to_an_event_page() {
    let golden = golden(JSON_ERRORS);
    for case in cases(&golden, "page_answers") {
        let pages = TcgPlusEventDetails::at(
            Answers::new(text(case)),
            "https://tcg.test/api",
            Arc::new(Instant::now),
        );
        same_layout(case, pages.json("https://tcg.test/api/u", "event 5"));
    }
}

#[test]
fn golden_odd_answers_to_the_event_search() {
    let golden = golden(JSON_ERRORS);
    for case in cases(&golden, "search_answers") {
        let search = TcgPlusEvents::at(Answers::new(text(case)), "https://tcg.test/api/list");
        same_layout(case, search.page("game_title_id=4", 0));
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
    assert_eq!(
        read_json_bytes(b"\xef\xbb\xbf[1]"),
        Ok(serde_json::json!([1]))
    );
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

proptest! {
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
