/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.411846
+ Revised: 	2026/12/20 15:43:36.134231
*/

//! The TCG+ account, the alerts and the rules of a card, clicked.

use super::pages::{Found, hold, let_go};
use bounty_board_ui_shared::harness::{App, Key, State};
use serde_json::{Value, json};
use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::GetWindowRect};

const WINDOW: &str = "sign_in_with_window";

/// What the card at `index` says of itself.
fn card(state: &State, index: usize) -> &Value {
    &state.page()["cards"][index]
}

fn account(state: &State, index: usize) -> &Value {
    &card(state, index)["account"]
}

/// Whether the element called `name` is in the header of the first card: over its first field.
fn in_header(state: &State, name: &str) -> bool {
    let first = state.whole("player-1-first-name").expect("the first field");
    let place = state.visible(name);
    place.is_some_and(|place| place.top + place.height < first.top)
}

#[test]
fn test_account_state_sits_in_the_card_header() {
    let app = Found::Everything.open();
    let state = app.state();
    assert_eq!(account(&state, 0)["pill"], "TCG+ · Signed in as Ana");
    for name in ["player-1-account", "player-1-sign-out", "player-1-more"] {
        assert!(in_header(&state, name), "{name}");
    }
    app.click("player-1-sign-out");
    let state = app.wait_for("signed out", |state| {
        account(state, 0)["state"] == "signed-out"
    });
    for name in ["player-1-sign-in", "player-1-use-token"] {
        assert!(in_header(&state, name), "{name}");
    }
    hold(&app, WINDOW);
    app.click("player-1-sign-in");
    let state = app.wait_for("waiting", |state| account(state, 0)["state"] == "waiting");
    for name in ["player-1-account", "player-1-cancel"] {
        assert!(in_header(&state, name), "{name}");
    }
    hold(&app, "close_sign_in_window");
    app.click("player-1-cancel");
    app.wait_for("the closing", |state| account(state, 0)["closing"] == true);
    for name in ["close_sign_in_window", WINDOW] {
        let_go(&app, name);
    }
    app.wait_for("the end", |state| account(state, 0)["state"] != "waiting");
    app.close();
}

#[test]
fn test_token_field_opens_under_the_header() {
    let app = Found::Two.open();
    app.click("player-1-use-token");
    let state = app.wait_for("the field", |state| {
        state.visible("player-1-token").is_some()
    });
    let place = |name: &str| state.whole(name).unwrap_or_else(|| panic!("no {name}"));
    let (header, token) = (place("player-1-sign-in"), place("player-1-token"));
    let (first, last) = (place("player-1-first-name"), place("player-1-bandai-id"));
    assert!(token.top > header.top + header.height);
    assert!(token.top + token.height < first.top);
    let end = last.left + last.width;
    assert!((token.left - first.left).abs() < 1.0);
    assert!(
        (token.left + token.width - end).abs() < 1.0,
        "the whole width"
    );
    app.click("player-1-token");
    app.wait_for("the keyboard", |state| {
        account(state, 0)["token"]["focused"] == true
    });
    app.type_text("token-2");
    app.wait_for("bullets", |state| {
        account(state, 0)["token"]["shown"] == "•••••••"
    });
    app.press(Key::Enter);
    let state = app.wait_for("signed in", |state| {
        account(state, 0)["state"] == "signed-in"
    });
    assert!(state.whole("player-1-token").is_none());
    app.close();
}

#[test]
fn test_sign_in_is_disabled_while_a_window_is_open() {
    let app = Found::Two.open();
    hold(&app, WINDOW);
    app.click("player-1-sign-in");
    let state = app.wait_for("waiting", |state| account(state, 0)["state"] == "waiting");
    assert_eq!(account(&state, 1)["can_sign_in"], false);
    app.click("player-2-sign-in");
    let_go(&app, WINDOW);
    let state = app.wait_for("signed in", |state| {
        account(state, 0)["state"] == "signed-in"
    });
    assert_eq!(account(&state, 1)["state"], "signed-out");
    let opened = state.page()["opened_over"].as_array().map(Vec::len);
    assert_eq!(opened, Some(1));
    app.close();
}

#[test]
fn test_sign_in_window_opens_over_the_app() {
    let app = Found::Two.open();
    app.click("player-1-sign-in");
    let state = app.wait_for("signed in", |state| {
        account(state, 0)["state"] == "signed-in"
    });
    let mut place = RECT::default();
    // SAFETY: the window of the process this test started, and a rectangle that outlives the call.
    assert_ne!(unsafe { GetWindowRect(app.window(), &raw mut place) }, 0);
    let (width, height) = (place.right - place.left, place.bottom - place.top);
    let expected = json!([[place.left, place.top, width, height]]);
    assert_eq!(state.page()["opened_over"], expected);
    app.close();
}

#[test]
fn unit_the_two_ways_to_sign_in_say_what_they_do() {
    let app = Found::Two.open();
    for (button, says) in [
        ("player-1-sign-in", "Opens the TCG+ site in a window"),
        ("player-1-use-token", "Sign in on the TCG+ website"),
    ] {
        app.hover(button);
        app.wait_for("its hint", |state| {
            let hints = state.hints();
            hints.first().is_some_and(|hint| hint.starts_with(says))
        });
    }
    app.close();
}

#[test]
fn unit_the_alerts_are_switched_found_and_tested_by_clicks() {
    let app = Found::Two.open();
    app.click("player-1-telegram-alerts");
    let missing = "Telegram is on but has no chat ID: nothing is sent";
    app.wait_for("the switch", |state| {
        state.page()["stored"][0]["telegram_alerts"] == true
            && state.visible("player-1-detect").is_some()
            && card(state, 0)["alerts"]["missing"] == missing
    });
    app.click("player-1-detect");
    app.wait_for("the chat", |state| {
        state.page()["stored"][0]["telegram_chat_id"] == "5"
    });
    app.click("player-1-test");
    app.wait_for("the test", |state| {
        let messages = state.messages();
        let told = messages.last().expect("a message");
        !told.0 && told.1.starts_with("Test sent on: Telegram")
    });
    app.click("player-1-telegram-alerts");
    app.wait_for("off", |state| {
        state.page()["stored"][0]["telegram_alerts"] == false
            && state.whole("player-1-detect").is_none()
            && state.whole("player-1-test").is_none()
    });
    app.close();
}

#[test]
fn test_other_says_it_covers_kinds_not_known_yet() {
    let app = Found::Everything.open();
    app.hover("rule-1-kind-other");
    app.wait_for("its hint", |state| {
        state.hints() == ["Also arms kinds of events the app doesn't know yet"]
    });
    app.close();
}

/// The only rule, once `reached` holds of it and it is stored.
fn rule(app: &App, what: &str, reached: impl Fn(&Value) -> bool) {
    app.wait_for(what, |state| {
        let rule = &card(state, 0)["rules"][0];
        rule["busy"] == false && reached(rule)
    });
}

#[test]
fn unit_a_rule_is_added_changed_and_deleted_by_clicks() {
    let app = Found::Nobody.open();
    app.click("players-add");
    app.click("player-1-add-rule");
    rule(&app, "the rule", |rule| rule["asks"].is_string());
    app.click("rule-1-kind-store-championship");
    rule(&app, "its type", |rule| {
        rule["kinds"] == json!(["Store Championship"])
    });
    app.click("rule-1-day-0");
    rule(&app, "its days", |rule| {
        rule["days"] == json!(["Tue", "Wed", "Thu", "Fri", "Sat", "Sun"])
    });
    app.click("rule-1-place");
    app.click("rule-1-place-store:30");
    rule(&app, "its place", |rule| rule["place"] == "store:30");
    app.click("rule-1-delete");
    app.wait_for("no rule", |state| card(state, 0)["rules"] == json!([]));
    app.close();
}

/// A line being stored answers nothing: what it shows is not stored yet.
#[test]
fn unit_a_rule_being_stored_is_dimmed() {
    let app = Found::Everything.open();
    hold(&app, "save_rule");
    app.click("rule-2-day-1");
    app.wait_for("the save", |state| {
        card(state, 0)["rules"][1]["busy"] == true
    });
    app.click("rule-2-day-2");
    app.click("rule-2-delete");
    let_go(&app, "save_rule");
    let state = app.wait_for("the rule", |state| {
        card(state, 0)["rules"][1]["busy"] == false
    });
    let days = &card(&state, 0)["rules"][1]["days"];
    assert_eq!(*days, json!(["Mon", "Wed", "Thu", "Fri", "Sat", "Sun"]));
    app.close();
}
