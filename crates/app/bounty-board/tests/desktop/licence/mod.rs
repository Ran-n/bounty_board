/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:49.866587
+ Revised: 	2026/12/20 23:23:57.466745
*/

//! The licence screen in the whole window, on a world whose app isn't activated: the ported cases of
//! `tests/desktop/test_licence.py`. A first start opens on it instead of the tabs and checks nothing; a malformed key is
//! refused in place; the right key, typed and sent with Enter, opens the tabs and lets the first check run.

use super::{app, assert_every_look};
use bounty_board::demo::{TWISTS_ENV, outside::asked};
use bounty_board_licence::testing::KEY;
use bounty_board_ui_shared::harness::{App, Key, State};
use serde_json::Value;
use std::path::Path;

/// The app on a world without a licence, its key field in use.
fn locked() -> App {
    let app = App::drawn(app().environment(TWISTS_ENV, "unlicensed"));
    app.wait_for("the key field in use", |state| {
        screen(state)["focused"] == true
    });
    app
}

fn screen(state: &State) -> &Value {
    &state.page()["lock"]
}

/// How often the made-up site and licence server were asked anything.
fn asked_of(home: &Path, port: &str) -> usize {
    asked(home).into_iter().filter(|(on, _)| on == port).count()
}

/// The key typed and sent with Enter.
fn send(app: &App, key: &str) {
    app.shortcut("end"); // once a frame was drawn with the keyboard in the field
    app.type_text(key);
    app.wait_for("the key typed", |state| {
        screen(state)["key"]
            .as_str()
            .is_some_and(|typed| !typed.is_empty())
    });
    app.press(Key::Enter);
}

#[test]
fn rendered_an_app_without_a_licence_shows_no_tab() {
    let app = locked();
    let state = app.state();
    assert_eq!(state.page()["locked"], true);
    assert!(state.names().iter().all(|name| !name.starts_with("tab-")));
    assert_eq!(screen(&state)["licensed"], false);
    assert_every_look(&app, "licence/locked");
    app.close();
}

#[test]
fn test_the_window_opens_on_the_licence_screen_and_checks_nothing() {
    let app = locked();
    app.wait_for_log("licensed=false");
    assert_eq!(asked_of(app.home(), "site"), 0, "no check");
    assert_eq!(app.errors(), "");
    app.close();
}

#[test]
fn test_a_malformed_key_is_refused_in_place() {
    let app = locked();
    let before = screen(&app.state())["message"].clone();
    send(&app, "BRN-12");
    let state = app.wait_for("the refusal", |state| {
        screen(state)["problem"] == true && screen(state)["message"] != before
    });
    assert_eq!(state.page()["locked"], true);
    assert_eq!(
        asked_of(app.home(), "licence server"),
        0,
        "a malformed key never goes to the server"
    );
    assert!(!app.log().contains("licence activation"), "{}", app.log());
    assert_every_look(&app, "licence/refused");
    app.close();
}

#[test]
fn test_the_right_key_opens_the_tabs_and_the_first_check_runs() {
    let app = locked();
    send(&app, KEY);
    app.wait_for_log("licensed: opening the tabs");
    let state = app.wait_for("the tabs", |state| state.page()["locked"] == false);
    assert!(state.visible("tab-settings").is_some(), "the rail is drawn");
    app.wait_for("the first check", |_| asked_of(app.home(), "site") >= 1);
    app.wait_for_log("site check finished ok=True");
    assert_eq!(app.errors(), "");
    app.close();
}
