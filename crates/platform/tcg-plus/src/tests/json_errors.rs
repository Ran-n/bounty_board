/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 18:55:22.146290
+ Revised: 	2026/12/20 01:12:11.893366
*/

//! The texts Python's `json.loads` refuses, refused in its words (`goldens/json_errors.json`): the decode error
//! itself, and what the event page reader and the event search make of it and of answers that are JSON but not
//! an object.

use super::Answers;
use super::goldens::{cases, golden};
use crate::details::TcgPlusEventDetails;
use crate::source::TcgPlusEvents;
use bounty_board_core::failures::SourceError;
use bounty_board_core::python::json::read_json;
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
