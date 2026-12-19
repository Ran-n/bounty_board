/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.327322
+ Revised: 	2026/12/16 03:56:14.141656
*/

//! The TCG+ window, the app's side: starting the window's process with its settings, what comes back on its
//! output, closing, signing in and visiting a page signed in. Fake processes.

use super::fakes::{FakeSpawner, Started};
use crate::child::look::Look;
use crate::sign_in::{AppSignInWindow, Options};
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::{Area, SignInWindow, SignInWindowError};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

pub(super) fn look() -> Look {
    Look {
        title: "Bounty Board – \"TCG+\" sign-in".to_owned(),
        visit_title: "Bounty Board – cancel on TCG+".to_owned(),
        loading: "Loading…".to_owned(),
        close: "Close".to_owned(),
        bg: "#32302f".to_owned(),
        fg: "#ebdbb2".to_owned(),
        dim: "#a89984".to_owned(),
        line: "#504945".to_owned(),
    }
}

struct Opened {
    window: Arc<AppSignInWindow>,
    _folder: tempfile::TempDir,
    folder: std::path::PathBuf,
}

fn window(spawner: &Arc<FakeSpawner>) -> Opened {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_owned();
    let window = AppSignInWindow::new(
        Arc::new(|| vec!["app.exe".to_owned(), "sign-in".to_owned()]),
        Arc::new(look),
        path.join("profile"),
        path.join("logs").join("sign-in-window.log"),
    )
    .with_options(Options {
        spawner: Arc::clone(spawner) as _,
        poll: Duration::from_millis(20),
        quit: Duration::from_millis(500),
        ..Options::default()
    });
    Opened {
        window: Arc::new(window),
        _folder: folder,
        folder: path,
    }
}

fn signs_in(child: &Started) {
    child.send(&json!({"token": " the-token \n"}));
    child.end(0);
}

fn failed_with(found: Result<Option<String>, SignInWindowError>, part: &str) -> bool {
    matches!(found, Err(SignInWindowError(ref message)) if message.contains(part))
}

#[test]
fn test_the_token_comes_back_and_the_window_closes() {
    let spawner = FakeSpawner::playing(signs_in);
    let opened = window(&spawner);
    let over = Area::new(10, 20, 1200, 900);
    assert_eq!(
        opened.window.capture(Some(over)).unwrap().as_deref(),
        Some("the-token")
    );
    let child = spawner.last();
    assert_eq!(child.args, ["app.exe", "sign-in"]);
    let config = child.config();
    assert_eq!(config["look"], json!(look()));
    assert_eq!(config["over"], json!([10, 20, 1200, 900]));
    assert_eq!(config["storage"], json!(opened.folder.join("profile")));
    // Python's window got a port and a one-time secret (len >= 32) to answer on; the Rust window answers on its own
    // standard output, a pipe only the app holds, so it gets neither
    assert!(
        config.get("port").is_none() && config.get("secret").is_none(),
        "{config}"
    );
    assert!(child.exit_code() == Some(0) && !child.killed());
    assert!(
        opened
            .folder
            .join("logs")
            .join("sign-in-window.log")
            .exists()
    );
}

#[test]
fn test_garbage_on_the_port_is_ignored() {
    let spawner = FakeSpawner::playing(|child| {
        child.write(b"not json\n");
        child.send(&json!({"token": "real"}));
    });
    let opened = window(&spawner);
    let (found, logged) = logs_at(tracing::Level::WARN, || opened.window.capture(None));
    assert_eq!(found.unwrap().as_deref(), Some("real"));
    assert!(logged.contains("unreadable message"), "{logged}");
    assert_eq!(spawner.last().config()["over"], Value::Null);
}

#[test]
fn test_closed_before_signing_in() {
    let opened = window(&FakeSpawner::playing(|child| child.end(0)));
    assert_eq!(opened.window.capture(None).unwrap(), None);
}

#[test]
fn test_a_window_that_crashes_says_so() {
    let opened = window(&FakeSpawner::playing(|child| child.end(3)));
    assert!(failed_with(
        opened.window.capture(None),
        "exit code 3, see sign-in-window.log"
    ));
}

#[test]
fn test_an_engine_failure_comes_back_as_an_error() {
    let spawner = FakeSpawner::playing(|child| child.send(&json!({"error": "WebView2 missing"})));
    let opened = window(&spawner);
    assert!(failed_with(opened.window.capture(None), "WebView2 missing"));
    // it didn't close by itself, so it was ended
    assert!(spawner.last().killed());
}

#[test]
fn test_a_window_that_will_not_start() {
    let opened = window(&FakeSpawner::broken("not found"));
    assert!(failed_with(opened.window.capture(None), "not found"));
    // and the next try starts afresh
    assert!(failed_with(opened.window.capture(None), "not found"));
}

/// Runs `call` on another thread, closes the window once it is open, and gives back what `call` got.
fn closed_while_open(
    spawner: &Arc<FakeSpawner>,
    call: impl FnOnce(&AppSignInWindow) -> Result<Option<String>, SignInWindowError> + Send + 'static,
) -> Option<String> {
    let opened = window(spawner);
    let window = Arc::clone(&opened.window);
    let worker = std::thread::spawn(move || call(&window));
    spawner.wait_started(1);
    opened.window.close();
    worker.join().unwrap().unwrap()
}

#[test]
fn test_close_ends_the_open_window() {
    let spawner = FakeSpawner::idle();
    assert_eq!(closed_while_open(&spawner, |w| w.capture(None)), None);
    assert!(spawner.last().killed());
}

#[test]
fn test_close_with_no_window_is_harmless() {
    window(&FakeSpawner::idle()).window.close();
}

#[test]
fn test_a_visit_opens_the_page_signed_in_and_brings_back_the_sessions_token() {
    let spawner = FakeSpawner::playing(|child| {
        child.send(&json!({"token": "renewed"}));
        child.end(0);
    });
    let opened = window(&spawner);
    let over = Area::new(10, 20, 1200, 900);
    let url = "https://www.bandai-tcg-plus.com/event/5";
    assert_eq!(
        opened
            .window
            .visit("tok", url, Some(over))
            .unwrap()
            .as_deref(),
        Some("renewed")
    );
    let config = spawner.last().config();
    assert_eq!(config["visit"], json!({"token": "tok", "url": url}));
    assert_eq!(config["over"], json!([10, 20, 1200, 900]));
    assert_eq!(config["look"], json!(look()));
}

#[test]
fn test_a_visit_ended_by_the_app_brings_back_nothing() {
    let spawner = FakeSpawner::idle();
    assert_eq!(
        closed_while_open(&spawner, |w| w.visit("tok", "https://x", None)),
        None
    );
    assert!(spawner.last().killed());
}

#[test]
fn test_a_visit_that_fails_says_so() {
    let spawner = FakeSpawner::playing(|child| child.send(&json!({"error": "WebView2 missing"})));
    assert!(failed_with(
        window(&spawner).window.visit("tok", "https://x", None),
        "WebView2 missing"
    ));
}

/// While a sign-in window is open, `second` is refused.
fn refused_while_open(
    second: impl FnOnce(&AppSignInWindow) -> Result<Option<String>, SignInWindowError>,
) {
    let spawner = FakeSpawner::idle();
    let opened = window(&spawner);
    let window = Arc::clone(&opened.window);
    let worker = std::thread::spawn(move || window.capture(None));
    spawner.wait_started(1);
    assert!(failed_with(second(&opened.window), "already open"));
    opened.window.close();
    worker.join().unwrap().unwrap();
}

#[test]
fn test_a_visit_shares_the_one_window_with_signing_in() {
    refused_while_open(|w| w.visit("tok", "https://x", None));
}

#[test]
fn test_one_window_at_a_time() {
    refused_while_open(|w| w.capture(None));
}
