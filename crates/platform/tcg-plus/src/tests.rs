/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.536547
+ Revised: 	2026/12/21 20:51:58.023217
*/

//! The ported Python tests of the TCG+ read side (`tests/adapters/tcg_plus/test_tcg_plus.py`, `test_robustness.py`,
//! `test_details.py`, `test_live_details.py`), case by case, against the saved answers in `fixtures/` (copies of
//! the Python app's `tests/fixtures/tcg_plus_*.json`) and a local server on 127.0.0.1, plus the goldens that hold
//! the parsers to the Python app's output.

mod account;
mod clamping;
mod details;
mod extremes;
mod format_reads;
mod goldens;
mod json_errors;
mod json_numbers;
mod live;
mod page;
mod page_order;
mod refusal_languages;
mod refusals;
mod robustness;
mod search;
mod values;

use crate::reader::PageReader;
use bounty_board_core::failures::SourceError;
use bounty_board_http::{Client, Route};
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// A direct client whose waits between tries are skipped.
fn client() -> Arc<Client> {
    Arc::new(
        Client::new(&Route::Direct)
            .expect("a direct client")
            .with_pause(|_| {}),
    )
}

/// A saved TCG+ answer.
fn fixture(name: &str) -> Value {
    let text = match name {
        "tcg_plus_events.json" => include_str!("../fixtures/tcg_plus_events.json"),
        "tcg_plus_event.json" => include_str!("../fixtures/tcg_plus_event.json"),
        "tcg_plus_masterdata.json" => include_str!("../fixtures/tcg_plus_masterdata.json"),
        other => panic!("no fixture {other}"),
    };
    serde_json::from_str(text).expect("a fixture is JSON")
}

/// A site whose every page is one text; it counts the master data reads.
pub(super) struct Answers {
    text: String,
    pub(super) master_reads: AtomicUsize,
    pub(super) asked: Mutex<Vec<String>>,
}

impl Answers {
    pub(super) fn new(text: &str) -> Arc<Self> {
        Arc::new(Self {
            text: text.to_owned(),
            master_reads: AtomicUsize::new(0),
            asked: Mutex::default(),
        })
    }
}

impl PageReader for Answers {
    fn fetch(&self, url: &str) -> Result<String, SourceError> {
        self.asked.lock().expect("asked").push(url.to_owned());
        if url.contains("masterdata") {
            self.master_reads.fetch_add(1, Ordering::SeqCst);
        }
        Ok(self.text.clone())
    }
}
