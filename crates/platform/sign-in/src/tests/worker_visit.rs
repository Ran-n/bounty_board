/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.651253
+ Revised: 	2026/12/16 03:56:14.540659
*/

//! The TCG+ window's visit: signing the site in with the player's token, opening the page, keeping the token the
//! site renews, logging the site's own calls that change something (never their bodies or queries).

use super::fakes::FakeView;
use super::worker::{clean_start, token, worker};
use crate::child::site::{Site, TOKEN_KEY};
use crate::child::view::Flags;
use crate::child::worker::log_calls;
use bounty_board_core::log_capture::logs_at;
use serde_json::{Map, Value, json};

/// A view whose reads find nothing and that asks to close once its recorded calls are used up.
fn recording(flags: &Flags, recorded: Vec<Value>) -> FakeView {
    let view = FakeView::new(Vec::new());
    *view.recorded.lock().unwrap() = recorded.into();
    let asked = flags.asked.clone();
    *view.on_read.lock().unwrap() = Some(Box::new(move |view| {
        if view.recorded.lock().unwrap().is_empty() {
            asked.set();
        }
    }));
    view
}

fn visiting(view: &FakeView, flags: &Flags, url: &str) -> Map<String, Value> {
    let mut held = token("tok");
    worker(view, flags, &view.site).visit(&mut held, "tok", url);
    held
}

#[test]
fn test_a_visit_signs_the_site_in_then_opens_the_page_and_keeps_the_renewed_token() {
    let flags = Flags::default();
    let view = FakeView::new(vec![json!("tok"), json!("renewed"), Value::Null]);
    *view.clean.lock().unwrap() = [Value::Null, json!(true)].into();
    let asked = flags.asked.clone();
    *view.on_read.lock().unwrap() = Some(Box::new(move |view| {
        if view.tokens_left() == 0 {
            asked.set();
        }
    }));
    let held = visiting(&view, &flags, "https://x/event/5");
    let mut expected = clean_start(&view.site);
    expected.extend(["sign in".to_owned(), "load https://x/event/5".to_owned()]);
    for _ in 0..4 {
        expected.extend(["read".to_owned(), "record".to_owned()]);
    }
    // no session left behind
    expected.extend(["cookies", "forget", "destroy"].map(str::to_owned));
    assert_eq!(view.calls(), expected);
    assert_eq!(held, token("renewed"));
}

#[test]
fn test_a_visit_logs_the_sites_own_calls_that_change_something() {
    let flags = Flags::default();
    let call = json!([{"method": "DELETE", "url": "https://api.bandai-tcg-plus.com/api/user/x", "status": 200}]);
    let view = recording(
        &flags,
        vec![json!(call.to_string()), json!("not json"), Value::Null],
    );
    let (_, logged) = logs_at(tracing::Level::INFO, || {
        visiting(&view, &flags, "https://x")
    });
    assert!(
        logged.contains("TCG+ site called DELETE /api/user/x: HTTP 200"),
        "{logged}"
    );
    assert!(
        logged.contains("unreadable record of the TCG+ site's calls: not json"),
        "{logged}"
    );
}

/// The log used to carry the URL with its query, the request body and 500 characters of the answer.
#[test]
fn regression_the_call_log_leaves_out_bodies_answers_and_query_strings() {
    let flags = Flags::default();
    let call = json!([{
        "method": "POST",
        "url": "https://api.bandai-tcg-plus.com/api/q?token=SECRET",
        "body": "ANSWER-TO-QUESTIONNAIRE",
        "status": 201,
        "answer": "PERSONAL-DATA",
    }]);
    let view = recording(&flags, vec![json!(call.to_string())]);
    let (_, logged) = logs_at(tracing::Level::TRACE, || {
        visiting(&view, &flags, "https://x")
    });
    assert!(
        logged.contains("TCG+ site called POST /api/q: HTTP 201"),
        "{logged}"
    );
    for secret in ["SECRET", "PERSONAL-DATA", "ANSWER-TO"] {
        assert!(!logged.contains(secret), "{logged}");
    }
}

#[test]
fn test_the_call_record_keeps_no_headers_bodies_or_answers_and_skips_reads() {
    let script = Site::default().record();
    assert!(!script.contains("setRequestHeader") && !script.contains("headers"));
    assert!(!script.contains("responseText") && !script.contains(".text()"));
    assert!(!script.replace("(body)", "").contains("body"));
    assert!(script.contains(r#"call.method !== "GET""#) && script.contains(r#"method !== "GET""#));
    assert!(script.contains("api.bandai-tcg-plus.com"));
}

#[test]
fn test_a_visit_closed_some_other_way_keeps_the_last_token_seen() {
    let flags = Flags::default();
    let view = FakeView::new(vec![json!("renewed")]);
    let closed = flags.closed.clone();
    *view.on_read.lock().unwrap() = Some(Box::new(move |view| {
        if view.tokens_left() == 0 {
            closed.set();
        }
    }));
    let held = visiting(&view, &flags, "https://x");
    assert_eq!(held, token("renewed"));
    assert!(!view.calls().contains(&"destroy".to_owned()));
}

#[test]
fn test_a_visit_closed_before_the_clean_page_opens_nothing() {
    let flags = Flags::default();
    flags.gone();
    let view = FakeView::new(Vec::new());
    visiting(&view, &flags, "https://x");
    assert_eq!(
        view.calls(),
        [
            "dress".to_owned(),
            format!("load {}", view.site.clean_url())
        ]
    );
}

#[test]
fn test_a_visit_that_cannot_sign_in_still_opens_the_page_and_logs_it() {
    let flags = Flags::default();
    flags.asked.set();
    let view = FakeView {
        sign_in: json!("not signed in"),
        ..FakeView::new(Vec::new())
    };
    let (_, logged) = logs_at(tracing::Level::DEBUG, || {
        let mut held = token("secret-tok");
        worker(&view, &flags, &view.site).visit(&mut held, "secret-tok", "https://x");
    });
    assert!(view.calls().contains(&"load https://x".to_owned()));
    assert!(
        logged.contains("could not sign the TCG+ window in") && !logged.contains("secret-tok"),
        "{logged}"
    );
}

#[test]
fn test_a_token_with_quotes_cannot_break_out_of_the_sign_in_script() {
    let token = r#"a"); evil(); (""#;
    let script = Site::default().signed_in_as(token);
    let set = format!(
        "localStorage.setItem({}, {});",
        json!(TOKEN_KEY),
        json!(token)
    );
    assert!(script.contains(&set), "{script}");
    assert!(!script.contains(r#"a"); evil()"#));
}

#[test]
fn test_a_leftover_session_stops_a_visit_before_the_page_opens() {
    let view = FakeView::new(Vec::new());
    *view.forget.lock().unwrap() = [json!("kept")].into();
    let held = visiting(&view, &Flags::default(), "https://x");
    assert!(
        held["error"]
            .as_str()
            .unwrap()
            .starts_with("could not clear an earlier TCG+ session")
    );
    assert!(!view.calls().contains(&"load https://x".to_owned()));
    assert_eq!(view.calls().last().map(String::as_str), Some("destroy"));
}

#[test]
fn test_a_record_of_calls_that_are_not_calls_logs_nothing() {
    for recorded in [
        json!(["odd", 5, null]).to_string(),
        json!({"method": "GET"}).to_string(),
        "[]".to_owned(),
    ] {
        let (_, logged) = logs_at(tracing::Level::TRACE, || log_calls(&json!(recorded)));
        assert!(
            !logged.contains("TCG+ site called") && !logged.contains("unreadable"),
            "{recorded}: {logged}"
        );
    }
}
