/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.626014
+ Revised: 	2026/12/23 15:00:25.179623
*/

//! The TCG+ window's own loops (start clean, read the token, sign the site in for a visit, clear the session)
//! against a fake page.

use super::fakes::{FakeView, THREW};
use crate::child::site::{ELSEWHERE, KEEP, Site, TOKEN_KEY};
use crate::child::view::{Flags, View};
use crate::child::worker::{LEFTOVER, Worker};
use bounty_board_core::log_capture::logs_at;
use serde_json::{Map, Value, json};
use std::sync::Mutex;
use std::time::Duration;

const QUICK: Duration = Duration::from_millis(1);

pub(super) fn worker<'a>(view: &'a FakeView, flags: &'a Flags, site: &'a Site) -> Worker<'a> {
    Worker {
        view,
        flags,
        dress: "dress",
        site,
        tick: QUICK,
    }
}

/// Every window first clears any session left on the clean page, once that page is there.
pub(super) fn clean_start(site: &Site) -> Vec<String> {
    let load = format!("load {}", site.clean_url());
    ["dress", &load, "clean?", "clean?", "cookies", "forget"]
        .map(str::to_owned)
        .to_vec()
}

fn watched(view: &FakeView, flags: &Flags) -> Vec<Map<String, Value>> {
    let sent = Mutex::new(Vec::new());
    worker(view, flags, &view.site).watch(&|message| sent.lock().unwrap().push(message));
    sent.into_inner().unwrap()
}

pub(super) fn token(value: &str) -> Map<String, Value> {
    Map::from_iter([("token".to_owned(), json!(value))])
}

#[test]
fn test_the_window_starts_clean_then_sends_the_token_once_the_session_is_gone() {
    // nothing there yet, then a read the page throws on while it navigates
    let view = FakeView::new(vec![
        Value::Null,
        json!({ THREW: "navigating" }),
        json!(" tok "),
    ]);
    *view.clean.lock().unwrap() = [Value::Null, json!(true)].into();
    let (sent, logged) = logs_at(tracing::Level::DEBUG, || watched(&view, &Flags::default()));
    if cfg!(windows) {
        assert!(logged.contains("script not run yet"), "{logged}");
    }
    let mut expected = clean_start(&view.site);
    expected.push(format!("load {}", view.site.url));
    expected.extend(["read", "read", "read", "cookies", "forget", "destroy"].map(str::to_owned));
    assert_eq!(view.calls(), expected);
    assert_eq!(sent, [token("tok")]);
}

#[test]
fn test_the_window_stops_reading_once_closed() {
    let flags = Flags::default();
    flags.gone();
    let view = FakeView::new(vec![json!("tok")]);
    let sent = watched(&view, &flags);
    assert!(
        !view.calls().contains(&"read".to_owned()) && !view.calls().contains(&"forget".to_owned())
    );
    assert!(sent.is_empty());
}

#[test]
fn test_the_clean_page_is_on_the_site() {
    let site = Site::default();
    assert!(site.clean_url().starts_with(&site.url));
    assert!(site.on_clean_page().contains(&site.clean_path));
    assert!(site.on_clean_page().contains(&site.host));
}

#[test]
fn test_a_session_that_will_not_clear_is_logged() {
    // clears at the start, not after
    let view = FakeView::new(vec![json!("tok")]);
    *view.forget.lock().unwrap() = [json!("forgotten"), json!("kept")].into();
    let (sent, logged) = logs_at(tracing::Level::ERROR, || watched(&view, &Flags::default()));
    assert_eq!(view.calls().iter().filter(|c| *c == "forget").count(), 6);
    assert!(
        logged.contains("could not clear the TCG+ session"),
        "{logged}"
    );
    // the player is still signed in; the leftover is in the log
    assert_eq!(sent, [token("tok")]);
}

#[test]
fn test_a_leftover_session_stops_the_sign_in_before_the_site_opens() {
    let view = FakeView::new(vec![json!("someone-elses")]);
    *view.forget.lock().unwrap() = [json!("kept")].into();
    let sent = watched(&view, &Flags::default());
    assert_eq!(
        sent,
        [Map::from_iter([("error".to_owned(), json!(LEFTOVER))])]
    );
    assert!(!view.calls().contains(&"read".to_owned()));
    assert_eq!(view.calls().last().map(String::as_str), Some("destroy"));
}

#[test]
fn test_the_window_ends_its_watch_when_closed_while_reading() {
    let flags = Flags::default();
    let view = FakeView::new(vec![Value::Null, Value::Null]);
    let closed = flags.closed.clone();
    *view.on_read.lock().unwrap() = Some(Box::new(move |_| closed.set()));
    let sent = watched(&view, &flags);
    assert_eq!(view.calls().iter().filter(|c| *c == "read").count(), 1);
    assert!(sent.is_empty() && !view.calls().contains(&"destroy".to_owned()));
}

/// Only a token read ended with the session cleared: closing the window while signed in to the site (but before the
/// next read) left that player's session in the window's profile.
#[test]
fn regression_a_sign_in_window_asked_to_close_leaves_no_session_behind() {
    let flags = Flags::default();
    let view = FakeView::new(vec![Value::Null]);
    let asked = flags.asked.clone();
    *view.on_read.lock().unwrap() = Some(Box::new(move |_| asked.set()));
    let sent = watched(&view, &flags);
    let calls = view.calls();
    assert_eq!(
        calls[calls.len() - 4..],
        ["read", "cookies", "forget", "destroy"]
    );
    assert!(sent.is_empty());
}

/// Alt+F4 closed the window at once, skipping the clean-up the title bar's button runs.
#[test]
fn regression_alt_f4_is_held_until_the_session_is_cleared_then_let_through() {
    let flags = Flags::default();
    // the first try only asks: the worker clears the session
    assert!(!flags.closing() && flags.asked.is_set());
    // the worker's own close, or a second try, goes through
    assert!(flags.closing());
}

#[test]
fn test_the_workers_own_close_is_never_held_back() {
    let (flags, view) = (Flags::default(), FakeView::new(Vec::new()));
    flags.leave(&view);
    assert_eq!(view.calls(), ["destroy"]);
    assert!(flags.closing());
}

#[test]
fn test_the_title_bars_close_button_does_nothing_before_the_window_is_attached() {
    let flags = Flags::default();
    flags.close_button();
    assert!(flags.asked.is_set() && !flags.closed.is_set());
}

#[test]
fn test_only_the_first_visit_choices_are_kept() {
    assert!(!KEEP.contains(&TOKEN_KEY));
    for kept in ["language", "countryCode", "gameTitleId"] {
        assert!(KEEP.contains(&kept), "{kept}");
    }
}

#[cfg(windows)]
#[test]
fn test_a_script_that_cannot_run_yet_gives_none() {
    let (tasks, queue) = std::sync::mpsc::channel();
    drop(queue);
    let gone = crate::engine::Proxy::new(0, tasks);
    let (value, logged) = logs_at(tracing::Level::DEBUG, || gone.evaluate("1"));
    assert_eq!(value, Value::Null);
    assert!(logged.contains("the window is gone"), "{logged}");
    // every other step the window can no longer take is logged too, never dropped unsaid
    let (_, logged) = logs_at(tracing::Level::WARN, || {
        gone.clear_cookies();
        gone.load_url("https://x");
        gone.destroy();
    });
    for said in [
        "cookies were not cleared: the window is gone",
        "no page opened in the window: the window is gone",
        "the window was not closed: it is gone already",
    ] {
        assert!(logged.contains(said), "{said}: {logged}");
    }
}

/// Python's page raises while it navigates (`RuntimeError('navigating')`): the script's value is then `None` and
/// the loop tries again. In Rust that is an answer that never came, or one that isn't JSON: both read as `Null`,
/// each logged.
#[cfg(windows)]
#[test]
fn test_a_script_the_page_threw_on_or_answered_oddly_gives_none() {
    use crate::engine::proxy::script_value;
    use std::sync::mpsc::RecvTimeoutError;
    let cases = [
        (Err(RecvTimeoutError::Timeout), "script not run yet"),
        (Err(RecvTimeoutError::Disconnected), "script not run yet"),
        (Ok("navigating".to_owned()), "its value is not JSON"),
    ];
    for (answer, said) in cases {
        let (value, logged) = logs_at(tracing::Level::DEBUG, || script_value(answer.clone()));
        assert_eq!(value, Value::Null, "{answer:?}");
        assert!(logged.contains(said), "{answer:?}: {logged}");
    }
    assert_eq!(
        script_value(Ok(r#"{"a": [1]}"#.to_owned())),
        json!({"a": [1]})
    );
}

/// With no connection the clean page never came up, and the title bar's button did nothing.
#[test]
fn regression_a_window_whose_site_never_comes_up_closes_when_asked() {
    let flags = Flags::default();
    let view = FakeView::new(vec![Value::Null]);
    *view.clean.lock().unwrap() = [json!(false)].into();
    flags.asked.set();
    let sent = watched(&view, &flags);
    let calls = view.calls();
    assert_eq!(calls.last().map(String::as_str), Some("destroy"));
    assert!(sent.is_empty() && !calls.contains(&"read".to_owned()));
}

/// A visit closed on another site cleared that site's storage and left the player's session in the profile.
#[test]
fn regression_a_window_closed_on_another_site_goes_back_to_clear_the_session() {
    let flags = Flags::default();
    let view = FakeView::new(vec![Value::Null]);
    *view.forget.lock().unwrap() = [
        json!("forgotten"),
        json!(ELSEWHERE),
        Value::Null,
        json!(ELSEWHERE),
        json!("forgotten"),
    ]
    .into();
    let asked = flags.asked.clone();
    *view.on_read.lock().unwrap() = Some(Box::new(move |_| asked.set()));
    watched(&view, &flags);
    let calls = view.calls();
    let clean = format!("load {}", view.site.clean_url());
    assert_eq!(
        calls[calls.len() - 7..],
        [
            "cookies",
            "forget",
            clean.as_str(),
            "forget",
            "forget",
            "forget",
            "destroy"
        ],
        "sent back once, however long the page takes"
    );
}
