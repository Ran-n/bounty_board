/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.351603
+ Revised: 	2026/12/16 03:56:14.166351
*/

//! The window's own process: where the TCG+ window goes, the title bar it adds to pages, its main with a fake
//! engine (the window asked for, the answer sent back, every close held until the session is cleared).

use super::app_window::look;
use super::fakes::{FakeEngine, FakeView, Lines};
use crate::child::look::{Look, dress};
use crate::child::place::{WINDOW_SIZE, place};
use crate::child::view::Showing;
use crate::child::{Sender, run_window};
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::Area;
use serde_json::{Value, json};
use std::io::Cursor;

const PRIMARY: Area = Area {
    left: 0,
    top: 0,
    width: 2560,
    height: 1440,
};
const LEFT: Area = Area {
    left: -2560,
    top: 0,
    width: 2560,
    height: 1440,
};
const SMALL: Area = Area {
    left: 2560,
    top: 0,
    width: 800,
    height: 600,
};

#[test]
fn test_centred_over_the_app() {
    let found = place(
        (1000, 800),
        Some(Area::new(200, 100, 1200, 900)),
        &[PRIMARY],
    );
    assert_eq!(found, Area::new(300, 150, 1000, 800));
}

#[test]
fn test_on_the_monitor_the_app_is_on() {
    let found = place(
        (1000, 800),
        Some(Area::new(-2000, 200, 1200, 900)),
        &[LEFT, PRIMARY],
    );
    assert_eq!((found.left, found.top), (-1900, 250));
}

#[test]
fn test_kept_inside_the_monitor() {
    let found = place(
        (1000, 800),
        Some(Area::new(2000, 1000, 600, 400)),
        &[PRIMARY],
    );
    assert_eq!(found, Area::new(1560, 640, 1000, 800));
}

#[test]
fn test_shrunk_to_a_small_monitor() {
    let found = place(
        (1000, 800),
        Some(Area::new(2600, 50, 300, 300)),
        &[PRIMARY, SMALL],
    );
    assert_eq!(found, Area::new(2560, 0, 800, 600));
}

#[test]
fn test_without_the_app_it_goes_on_the_primary_monitor() {
    // listed first, as Windows may
    let portrait = Area::new(4000, -1362, 1234, 2194);
    assert_eq!(
        place((1000, 800), None, &[portrait, LEFT, PRIMARY]),
        Area::new(780, 320, 1000, 800)
    );
}

#[test]
fn test_with_no_monitors_known() {
    assert_eq!(place((1000, 800), None, &[]), Area::new(0, 0, 1000, 800));
}

#[test]
fn test_the_title_bar_script_carries_the_look_safely() {
    let script = dress(&look());
    // quotes in the title can't break out of the string
    assert!(
        script.contains(&json!(look().title).to_string()),
        "{script}"
    );
    assert!(script.contains("bb-drag") && script.contains(r#"window.ipc.postMessage("close")"#));
    let start =
        script.find("style.textContent = ").expect("the style") + "style.textContent = ".len();
    let end = script[start..].find(";\n").expect("its end") + start;
    let css: String = serde_json::from_str(&script[start..end]).expect("a JSON string");
    assert!(
        css.contains("#onetrust-consent-sdk { display: none !important; }"),
        "{css}"
    );
    assert!(script.contains("OneTrust.RejectAll()") && script.contains("#32302f"));
}

fn escaped_look() -> Look {
    Look {
        title: "Sign <in>".to_owned(),
        visit_title: "Cancel <there>".to_owned(),
        loading: "Loading <b>".to_owned(),
        close: "Close".to_owned(),
        bg: "#111".to_owned(),
        fg: "#eee".to_owned(),
        dim: "#999".to_owned(),
        line: "#333".to_owned(),
    }
}

/// Runs the TCG+ window's main on `engine` with these settings; its exit code and what it sent.
fn run(engine: &FakeEngine, over: Option<[i32; 4]>, visit: Option<Value>) -> (i32, Vec<Value>) {
    let mut config =
        json!({"storage": "C:/profile", "look": escaped_look(), "over": over, "tick_ms": 10});
    if let Some(visit) = visit {
        config["visit"] = visit;
    }
    let lines = Lines::default();
    let mut input = Cursor::new(format!("{config}\n").into_bytes());
    let code = run_window(&mut input, &Sender::new(Box::new(lines.clone())), engine);
    (code, lines.messages())
}

#[test]
fn test_the_window_process_opens_the_window_over_the_app() {
    let engine = FakeEngine::default();
    let (code, sent) = run(&engine, Some([100, 50, 1200, 900]), None);
    assert!(code == 0 && sent.is_empty());
    let created = engine.created();
    assert!(created.title == "Sign <in>" && created.frameless && created.background == "#111");
    // page text is escaped
    let html = created.html.clone().unwrap_or_default();
    assert!(
        html.contains("Loading &lt;b&gt;") && !html.contains("<b>"),
        "{html}"
    );
    let expected = place(
        WINDOW_SIZE,
        Some(Area::new(100, 50, 1200, 900)),
        &[Area::new(0, 0, 1920, 1080)],
    );
    assert_eq!(created.area, expected);
    assert_eq!(created.storage, std::path::PathBuf::from("C:/profile"));
    // the settings came on standard input: none is left in the environment (Python's SIGN_IN_ENV)
    assert!(super::process::no_variable_holds("C:/profile"));
    assert_eq!(created.showing, Showing::Shown);
    assert!(
        created
            .on_load
            .is_some_and(|script| script.contains("bb-bar"))
    );
    // the title bar's close button: the worker clears the session, then closes
    let flags = engine.flags();
    flags.close_button();
    assert!(flags.asked.is_set() && !flags.closed.is_set());
    // the work started is the sign-in's watch, on the window: it opens TCG+ and reads the token there
    let view = FakeView::new(vec![]);
    engine.run_work(&view);
    let calls = view.calls();
    let opened = format!("load {}", view.site.url);
    let at = calls.iter().position(|call| *call == opened);
    assert!(
        at.is_some_and(|at| calls[at..].iter().any(|call| call == "forget"))
            && calls.last().map(String::as_str) == Some("destroy"),
        "{calls:?}"
    );
}

#[test]
fn test_the_window_process_without_the_app_position() {
    let engine = FakeEngine::default();
    assert_eq!(run(&engine, None, None).0, 0);
    assert!(engine.created().area.left >= 0);
}

#[test]
fn test_an_engine_failure_is_sent_back_to_the_app() {
    let engine = FakeEngine::failing("RuntimeError", "no WebView2");
    let ((code, sent), logged) = logs_at(tracing::Level::ERROR, || run(&engine, None, None));
    assert_eq!(code, 1);
    assert_eq!(sent, [json!({"error": "RuntimeError: no WebView2"})]);
    assert!(logged.contains("TCG+ window failed"), "{logged}");
}

#[test]
fn test_the_window_process_for_a_visit_sends_back_the_token_once_closed() {
    let engine = FakeEngine::default();
    let visit = json!({"token": "tok", "url": "https://x/event/5"});
    let (code, sent) = run(&engine, None, Some(visit));
    // the fake engine runs no page, so nothing renewed it
    assert!(code == 0 && sent == [json!({"token": "tok"})]);
    assert_eq!(engine.created().title, "Cancel <there>");
    // the title bar's close button: the window clears the session first
    let flags = engine.flags();
    flags.close_button();
    assert!(flags.asked.is_set() && !flags.closed.is_set());
    // the work started is the visit, on the window, with the token and the page
    let view = FakeView::new(vec![]);
    engine.run_work(&view);
    let scripts = view.scripts.lock().unwrap().clone();
    assert!(
        scripts.contains(&view.site.signed_in_as("tok")),
        "{scripts:?}"
    );
    let calls = view.calls();
    assert!(
        calls.contains(&"load https://x/event/5".to_owned())
            && calls.last().map(String::as_str) == Some("destroy"),
        "{calls:?}"
    );
}

#[test]
fn test_a_visit_without_its_page_is_refused() {
    let (code, sent) = run(&FakeEngine::default(), None, Some(json!({"token": "tok"})));
    assert!(code == 2 && sent.is_empty());
}

#[test]
fn test_the_window_needs_the_app_to_start_it() {
    let mut input = Cursor::new(Vec::new());
    let code = run_window(
        &mut input,
        &Sender::new(Box::new(Lines::default())),
        &FakeEngine::default(),
    );
    assert_eq!(code, 2);
}

#[test]
fn test_the_window_process_holds_every_close_until_the_session_is_cleared() {
    let engine = FakeEngine::default();
    run(&engine, None, None);
    let flags = engine.flags();
    assert!(!flags.closing() && flags.closing());
    assert!(flags.asked.is_set());
}
