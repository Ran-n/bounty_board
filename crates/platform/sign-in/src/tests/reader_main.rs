/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.500438
+ Revised: 	2026/12/16 03:56:14.363891
*/

//! The hidden page reader's own process: waiting for the page (and for a bot wall's challenge to go), sending its
//! HTML or the error, and its main with a fake engine.

use super::fakes::{FakeEngine, Lines};
use crate::child::reader::{HTML, Timing, challenged, loaded, read};
use crate::child::view::{Flags, Showing, View};
use crate::child::{Sender, run_reader};
use bounty_board_core::log_capture::logs_at;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::Mutex;
use std::time::Duration;

const URL: &str = "https://www.tixr.com/e/200848";

/// A hidden window's page: `states` is what each load check finds (`true` = loaded).
struct FakePage {
    states: Mutex<VecDeque<Value>>,
    html: Value,
    challenged: bool,
    destroyed: Mutex<bool>,
}

impl FakePage {
    fn new(states: Vec<Value>) -> Self {
        Self {
            states: Mutex::new(states.into()),
            html: json!("<html>ok</html>"),
            challenged: false,
            destroyed: Mutex::new(false),
        }
    }
}

impl View for FakePage {
    fn evaluate(&self, script: &str) -> Value {
        if script == loaded() {
            return self
                .states
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(json!(false));
        }
        if script == HTML {
            return self.html.clone();
        }
        assert_eq!(script, challenged(), "an unexpected script");
        json!(self.challenged)
    }

    fn clear_cookies(&self) {}

    fn load_url(&self, _: &str) {}

    fn destroy(&self) {
        *self.destroyed.lock().unwrap() = true;
    }
}

const QUICK: Timing = Timing {
    load: Duration::from_millis(200),
    settle: Duration::from_millis(1),
    tick: Duration::from_millis(1),
};

fn read_back(page: &FakePage) -> Vec<Map<String, Value>> {
    let sent = Mutex::new(Vec::new());
    read(
        page,
        &Flags::default(),
        &|message| sent.lock().unwrap().push(message),
        QUICK,
    );
    sent.into_inner().unwrap()
}

fn one(name: &str, value: &str) -> Vec<Map<String, Value>> {
    vec![Map::from_iter([(name.to_owned(), json!(value))])]
}

#[test]
fn test_the_window_sends_the_page_once_loaded() {
    // a check the page can't answer yet (Python's page raises 'navigating') reads as Null in Rust: the engine
    // turns a script that threw or never answered into Null (test_a_script_the_page_threw_on_or_answered_oddly_gives_none)
    let page = FakePage::new(vec![json!(false), Value::Null, json!(true)]);
    assert_eq!(read_back(&page), one("html", "<html>ok</html>"));
    assert!(*page.destroyed.lock().unwrap() && page.states.lock().unwrap().is_empty());
}

#[test]
fn test_a_page_still_behind_a_challenge_is_an_error() {
    let page = FakePage {
        challenged: true,
        ..FakePage::new(Vec::new())
    };
    assert_eq!(
        read_back(&page),
        one("error", "still behind the bot wall's challenge after 0.2 s")
    );
    assert!(*page.destroyed.lock().unwrap());
}

#[test]
fn test_a_page_that_never_loads_is_an_error() {
    let page = FakePage::new(Vec::new());
    assert_eq!(read_back(&page), one("error", "not loaded after 0.2 s"));
    assert!(*page.destroyed.lock().unwrap());
}

#[test]
fn test_a_page_that_loads_but_cannot_be_read_keeps_waiting_then_errors() {
    let page = FakePage {
        html: Value::Null,
        ..FakePage::new(vec![json!(true)])
    };
    assert_eq!(read_back(&page), one("error", "not loaded after 0.2 s"));
    assert!(*page.destroyed.lock().unwrap());
}

#[test]
fn test_the_load_check_waits_for_the_challenge_to_go() {
    let loaded = loaded();
    assert!(loaded.contains("captcha-delivery") && loaded.contains("!!document.querySelector"));
    assert!(loaded.contains(r#"document.readyState === "complete""#));
    assert!(challenged().contains("captcha-delivery"));
}

fn run(engine: &FakeEngine, input: &str) -> (i32, Vec<Value>) {
    let lines = Lines::default();
    let code = run_reader(
        &mut Cursor::new(input.as_bytes().to_vec()),
        &Sender::new(Box::new(lines.clone())),
        engine,
    );
    (code, lines.messages())
}

#[test]
fn test_the_window_needs_the_app_to_start_it() {
    assert_eq!(run(&FakeEngine::default(), "").0, 2);
}

#[test]
fn test_the_window_process_opens_a_hidden_window_on_the_page() {
    let engine = FakeEngine::default();
    let config = json!({"storage": "C:/p", "url": URL});
    let lines = Lines::default();
    let code = run_reader(
        &mut Cursor::new(format!("{config}\n").into_bytes()),
        &Sender::new(Box::new(lines.clone())),
        &engine,
    );
    assert!(code == 0 && lines.messages().is_empty());
    let created = engine.created();
    assert_eq!(
        (created.title.as_str(), created.url.as_deref()),
        ("Bounty Board", Some(URL))
    );
    assert_eq!(created.showing, Showing::Hidden);
    assert_eq!(created.storage, std::path::PathBuf::from("C:/p"));
    // the work started is the page read (Python's `page_window._read`) on the window, sending to the app
    let page = FakePage::new(vec![json!(true)]);
    engine.run_work(&page);
    assert_eq!(lines.messages(), [json!({"html": "<html>ok</html>"})]);
    assert!(*page.destroyed.lock().unwrap());
}

#[test]
fn test_an_engine_failure_is_sent_back_to_the_app() {
    let engine = FakeEngine::failing("RuntimeError", "no WebView2");
    let config = json!({"storage": "C:/p", "url": URL});
    let ((code, sent), logged) = logs_at(tracing::Level::ERROR, || {
        run(&engine, &format!("{config}\n"))
    });
    assert_eq!(code, 1);
    assert_eq!(sent, [json!({"error": "RuntimeError: no WebView2"})]);
    assert!(logged.contains("page window failed"), "{logged}");
}
