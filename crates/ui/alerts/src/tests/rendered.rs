/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:39.242116
+ Revised: 	2026/12/21 01:46:39.242116
*/

//! The tab as it is drawn and clicked: the ported cases of `tests/desktop/test_alerts.py`, the link of an opened alert,
//! and its looks.

use super::pages::Found;
use bounty_board_ui_shared::harness::{App, Appearance, Notches, State};
use serde_json::{Value, json};

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;
/// The alert of the ported tests: a new product, with a link, that Telegram failed to deliver.
const BOOSTER: &str = "alert-99";

/// Compares what is shown with its baselines: dark and light, wide and narrow, and in Spanish, the language with the
/// longest words, at the least width. The pointer is out of the way, and the window is left wide and in English.
fn assert_every_look(app: &App, state: &str) {
    for (look, appearance, language, width) in [
        ("dark", Appearance::Dark, "en", WIDE),
        ("light", Appearance::Light, "en", WIDE),
        ("narrow_dark", Appearance::Dark, "en", NARROW),
        ("narrow_light", Appearance::Light, "en", NARROW),
        ("narrow_spanish", Appearance::Dark, "es", NARROW),
    ] {
        app.resize(width, 820.0);
        app.look("gruvbox", appearance, language);
        app.hover_at((f64::from(width) - 6.0, 6.0));
        app.assert_looks(
            env!("CARGO_MANIFEST_DIR"),
            &format!("alerts_{state}_{look}"),
        );
    }
    app.resize(WIDE, 820.0);
    app.look("gruvbox", Appearance::Dark, "en");
}

/// The tab with its log read.
fn listed() -> App {
    let app = Found::Listed.open();
    app.wait_for("the alerts", |state| state.page()["loaded"] == true);
    app
}

/// The entry called `id` as the tab tells it.
fn entry(state: &State, id: i64) -> Value {
    let entries = state.page()["entries"].as_array().expect("the entries");
    let found = entries.iter().find(|entry| entry["id"] == id);
    found.cloned().unwrap_or(Value::Null)
}

#[test]
fn rendered_alerts_listed() {
    let app = listed();
    let state = app.state();
    assert_eq!(entry(&state, 2)["open"], true, "left open last time");
    assert_eq!(
        entry(&state, 11)["chips"],
        json!(["Email → ana_op ✓", "Desktop ✓", "Telegram ✗"])
    );
    assert_eq!(entry(&state, 10)["icon"], "WarningAmber");
    assert_every_look(&app, "listed");
    app.close();
}

#[test]
fn rendered_no_alerts_yet() {
    let app = Found::Empty.open();
    app.wait_for("nothing", |state| state.visible("alerts-nothing").is_some());
    assert_eq!(app.state().page()["nothing"], "No alerts yet.");
    assert_every_look(&app, "empty");
    app.close();
}

#[test]
fn rendered_alerts_being_read() {
    let app = Found::Loading.open();
    assert_eq!(app.state().page()["loaded"], false);
    assert_every_look(&app, "loading");
    app.close();
}

#[test]
fn rendered_send_test_notification_reaches_the_channels() {
    let app = listed();
    let sent = app.state().page()["sent"]
        .as_u64()
        .expect("how many were sent");
    app.click("alerts-send-test");
    let state = app.wait_for("a test notification delivered", |state| {
        state.page()["sent"].as_u64() > Some(sent) && state.page()["send_test"] == true
    });
    assert_eq!(state.messages(), [(false, "Test sent on: test")]);
    app.wait_for("the test in the log", |state| {
        state.page()["entries"][0]["title"] == "Test notification"
    });
    app.close();
}

#[test]
fn rendered_mark_all_read_clears_the_badge() {
    let app = listed();
    assert!(
        app.state().page()["unread"].as_u64() > Some(0),
        "nothing unread to start with"
    );
    app.click("alerts-mark-read");
    let state = app.wait_for("every alert read, and the header told", |state| {
        state.page()["asked"] == json!(["RefreshHeader"])
            && state.page()["entries"][0]["read"] == true
    });
    assert_eq!(state.page()["unread"], 0);
    assert_eq!(state.page()["mark_read"], false, "nothing left to mark");
    assert_eq!(state.messages(), [(false, "Marked 6 alerts as read.")]);
    assert_every_look(&app, "all_read");
    app.close();
}

#[test]
fn rendered_an_opened_alert_shows_its_body_and_opens_its_link() {
    let app = listed();
    app.wheel(
        "alerts-list",
        bounty_board_ui_shared::harness::Notches::Down(30),
    );
    app.wait_for("the booster in sight", |state| {
        state.visible(BOOSTER).is_some()
    });
    app.click(BOOSTER);
    let state = app.wait_for("the booster open", |state| entry(state, 99)["open"] == true);
    assert_eq!(entry(&state, 99)["body"], "A new booster.");
    assert_eq!(entry(&state, 99)["icon"], "NewReleasesOutlined");
    let link = format!("{BOOSTER}-link");
    app.wheel("alerts-list", Notches::Down(30)); // it grew at the end of the list
    app.wait_for("the link in sight", |state| state.visible(&link).is_some());
    app.click(&link);
    let state = app.wait_for("the link opened", |state| !state.links().is_empty());
    assert_eq!(state.links(), ["https://example.test/p"]);
    assert_eq!(
        entry(&state, 99)["open"],
        true,
        "the link button opens no more than the link"
    );
    app.click(&format!("{BOOSTER}-body"));
    app.click(&format!("{BOOSTER}-toggle"));
    let state = app.wait_for("the booster closed", |state| {
        entry(state, 99)["open"] == false
    });
    assert_eq!(
        state.page()["saved"]["open"],
        json!([1, 2]),
        "one click, one toggle"
    );
    app.close();
}
