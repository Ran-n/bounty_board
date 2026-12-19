/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.851127
+ Revised: 	2026/12/16 03:56:15.203765
*/

//! The TCG+ account against a local fake of its API (`fake`): signing in, renewing the session, entry
//! conditions, entering, withdrawing and the list of entries, with every refusal turned into an outcome or an
//! error. Nothing reaches TCG+.

mod cancel;
mod conditions;
mod entering;
mod entries;
mod failures;
mod fake;
mod goldens;
mod profile;
mod refusals;
mod unit;

use crate::TcgPlusAccounts;
use bounty_board_core::failures::SourceError;
use bounty_board_entries::{Question, QuestionKind};
use bounty_board_i18n::Translator;
use fake::FakeApi;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

const TOKEN: &str = "jwt-abc";
const EVENT: i64 = 8_164_001;
const MASTER: &str = r#"{"success": {"master": {"app_version": [{"logical_name": "app", "value": "2.63.1", "sort_order": 1}]}}}"#;
/// How long the account waits on each step of a call in these tests: a slow fake answer times it out.
const QUICK: Duration = Duration::from_millis(300);

/// The app's words in English, for the refusals.
fn english() -> &'static Translator {
    static ENGLISH: OnceLock<Translator> = OnceLock::new();
    ENGLISH.get_or_init(|| {
        let translator = Translator::bundled();
        translator.choose("en");
        translator
    })
}

/// The account on `api`, and the pauses its retries took (recorded, not waited).
fn account_on(api: &FakeApi) -> (TcgPlusAccounts, Arc<Mutex<Vec<Duration>>>) {
    let pauses = Arc::new(Mutex::new(Vec::new()));
    let (kept, gate) = (Arc::clone(&pauses), api.gate());
    // a pause also opens a fake that refused the first try (TCG+ back after a moment)
    let client = bounty_board_http::Client::new(&bounty_board_http::Route::Direct)
        .expect("a client")
        .with_pause(move |pause| {
            gate.open();
            kept.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(pause);
        });
    let account = TcgPlusAccounts::at(client, &api.url("/api"), english()).with_timeout(QUICK);
    (account, pauses)
}

fn account(api: &FakeApi) -> TcgPlusAccounts {
    account_on(api).0
}

fn played() -> Question {
    Question::new(
        144_089,
        QuestionKind::Single,
        "Have you played One Piece Card Game before?",
    )
    .required()
    .with_options(["Yes", "No"])
}

fn noticed() -> Question {
    Question::new(
        144_090,
        QuestionKind::Single,
        "How did you notice this event?",
    )
    .required()
    .with_options([
        "Social Media",
        "Store information",
        "Friend",
        "Official Webpage (https://en.onepiece-cardgame.com/beginners/)",
        "Other",
    ])
}

fn is_layout(error: &SourceError, part: &str) -> bool {
    matches!(error, SourceError::Layout(message) if message.contains(part))
}

/// Whether one captured line says `message` at `level` (`WARN`, `INFO`…): Python's check of `levelno` and
/// the message on the same record.
fn logged_at(logged: &str, level: &str, message: &str) -> bool {
    logged
        .lines()
        .any(|line| line.contains(message) && line.split_whitespace().nth(1) == Some(level))
}
