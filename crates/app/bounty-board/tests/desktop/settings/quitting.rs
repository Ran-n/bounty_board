/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 22:50:23.602561
+ Revised: 	2026/12/20 23:23:57.435976
*/

//! What is typed when the app quits is kept: a field still being typed in when the window is closed or the session
//! ends is saved before the shutdown, and a save to the credential store still under way is waited for.

use super::{asked_of, into_sight};
use crate::{again, app, saved};
use bounty_board::demo::TWISTS_ENV;
use bounty_board_ui_shared::harness::App;
use serde_json::json;
use windows_sys::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};

/// The Settings tab, with `text` typed at the end of the followed words, the field still in use.
fn typed_in_the_keywords(app: &App, text: &str) {
    app.click("tab-settings");
    app.wait_for("the tab", |state| state.page()["tab"] == "settings");
    into_sight(app, "following-keywords");
    app.click("following-keywords");
    app.wait_for("the keyboard in the field", |state| {
        state.page()["shown"]["keywords"]["focused"] == true
    });
    app.type_text(text);
    app.wait_for("the words typed", |state| {
        let typed = state.page()["shown"]["keywords"]["text"].as_str();
        typed.is_some_and(|typed| typed.ends_with(text))
    });
    let words = saved(app.home())["event_keywords"].clone();
    assert!(
        !words.to_string().contains("Kaido"),
        "not saved before it is left: {words}"
    );
}

#[test]
fn test_a_word_typed_then_the_window_closed_is_saved() {
    let app = App::drawn(app());
    typed_in_the_keywords(&app, ", Kaido");
    let app = again(app);
    let words = saved(app.home())["event_keywords"].clone();
    assert!(
        words
            .as_array()
            .is_some_and(|words| words.contains(&json!("Kaido"))),
        "{words}"
    );
    app.close();
}

/// Windows ends the process as soon as the session's end is answered: by then the file holds what was typed.
#[test]
fn test_a_word_typed_then_the_session_ended_is_saved() {
    let mut app = App::drawn(app());
    typed_in_the_keywords(&app, ", Kaido");
    assert_eq!(app.send(WM_QUERYENDSESSION, 0), 1, "the session may end");
    app.send(WM_ENDSESSION, 1);
    let words = saved(app.home())["event_keywords"].clone();
    assert!(
        words
            .as_array()
            .is_some_and(|words| words.contains(&json!("Kaido"))),
        "{words}"
    );
    assert!(app.exit().success());
}

/// The slow world's Settings tab, with a token typed and the field still in use.
fn typed_a_token() -> App {
    let app = App::drawn(app().environment(TWISTS_ENV, "slow-vault"));
    app.click("tab-settings");
    app.wait_for("the tab", |state| state.page()["tab"] == "settings");
    into_sight(&app, "telegram-token");
    app.click("telegram-token");
    app.wait_for("the keyboard in the field", |state| {
        state.page()["shown"]["channels"]["secrets"][1]["focused"] == true
    });
    app.type_text("123:abc");
    app.wait_for("the token typed", |state| {
        let token = &state.page()["shown"]["channels"]["secrets"][1];
        token["shown"]
            .as_str()
            .is_some_and(|shown| shown.chars().count() == 7)
    });
    app
}

/// The token was kept before the app ended, and the wait for it said so.
fn assert_kept(app: &App) {
    let vault = asked_of(app.home(), "credential store");
    assert!(
        vault.contains(&json!({"write": "telegram_token"})),
        "{vault:?}"
    );
    let last = vault.last();
    assert_eq!(
        last,
        Some(&json!({"written": "telegram_token"})),
        "kept before the end"
    );
    let log = app.log();
    assert!(log.contains("waiting for 1 save(s) under way"), "{log}");
    assert!(!log.contains("still under way after"), "{log}");
}

/// A token typed and the window closed at once: its save to the credential store is still under way, and the app
/// waits for it before it ends.
#[test]
fn test_a_secret_still_being_saved_when_the_window_closes_is_kept() {
    let mut app = typed_a_token();
    app.post_close();
    assert!(app.exit().success());
    assert_kept(&app);
}

/// The same when the session ends: the answer to Windows waits for the save, so it is kept by then.
#[test]
fn test_a_secret_still_being_saved_when_the_session_ends_is_kept() {
    let mut app = typed_a_token();
    assert_eq!(app.send(WM_QUERYENDSESSION, 0), 1, "the session may end");
    app.send(WM_ENDSESSION, 1);
    assert_kept(&app);
    assert!(app.exit().success());
}
