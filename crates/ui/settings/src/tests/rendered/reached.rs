/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:07.059693
+ Revised: 	2026/12/20 17:09:12.446911
*/

//! What alerts the user and how it reaches them (`test_views.py`, `test_stores.py`).

use super::{ALERTS, CHANNELS, HEIGHT, assert_every_look, bring};
use crate::tests::pages::Found;
use bounty_board_settings::AlertSwitch;
use bounty_board_ui_shared::harness::{App, Key, Place, State};
use serde_json::json;

#[test]
fn rendered_what_alerts_and_how() {
    let app = Found::Used.open();
    assert_every_look(&app, "alerts", Some(ALERTS));
    assert_every_look(&app, "channels", Some(CHANNELS));
    app.close();
}

fn switches(state: &State) -> [Place; 11] {
    AlertSwitch::ALL.map(|which| {
        let place = state.whole(&format!("alert-{}", which.name()));
        place.expect("a switch")
    })
}

/// How many switches stand beside each other on the first line.
fn columns(switches: &[Place]) -> usize {
    let first = switches[0].top;
    let beside = |place: &&Place| (place.top - first).abs() < 1.0;
    switches.iter().take_while(beside).count()
}

#[test]
fn rendered_settings_alert_switches_share_a_grid_of_columns() {
    let english = bounty_board_i18n::Translator::bundled();
    let label = |which: AlertSwitch| english.t(&format!("settings.alerts.{}", which.name()), &[]);
    let labels = AlertSwitch::ALL.map(label);
    let first = [
        "New event pages",
        "New tournaments in my regions",
        "New products",
    ];
    assert_eq!(labels[..3], first);
    assert!(labels.contains(&"Registration opening".to_owned()));
    let app = Found::New.open();
    for (width, expected) in [(1200.0, 3_u8), (1199.0, 2), (768.0, 2), (760.0, 1)] {
        app.resize(width, HEIGHT);
        let state = bring(&app, ALERTS);
        let switches = switches(&state);
        assert_eq!(columns(&switches), usize::from(expected), "at {width}");
        let grid = state.whole("settings-switches").expect("the grid");
        let step = (switches[1].left - grid.left) / grid.width;
        let even = if expected == 1 {
            0.0
        } else {
            1.0 / f64::from(expected)
        };
        assert!((step - even).abs() < 0.02, "{step} at {width}");
    }
    app.close();
}

/// The places from the top down of everything whose name starts so.
fn tops(state: &State, start: &str) -> Vec<f64> {
    let names = state.names().into_iter();
    let places = names
        .filter(|name| name.starts_with(start))
        .filter_map(|name| state.whole(name));
    let mut tops: Vec<f64> = places.map(|place| place.top).collect();
    tops.sort_by(f64::total_cmp);
    tops
}

#[test]
fn rendered_settings_store_event_type_chips_sit_with_the_other_alert_settings() {
    let app = Found::New.open();
    let state = app.state();
    let inside = ["alerts-tournament-", "alerts-store-event-", "alert-"];
    let order: Vec<f64> = inside
        .into_iter()
        .flat_map(|start| tops(&state, start))
        .collect();
    assert!(
        order.is_sorted(),
        "tournaments, then store events, then the switches: {order:?}"
    );
    let alerts = state.whole(ALERTS.0).expect("the alerts").top;
    let channels = state.whole(CHANNELS.0).expect("the channels").top;
    assert!(alerts < order[0] && order[order.len() - 1] < channels);
    app.close();
}

/// A saved secret is bullets until its eye is clicked.
#[test]
fn rendered_a_secret_is_masked_until_its_eye_is_clicked() {
    let app = Found::Used.open();
    bring(&app, CHANNELS);
    let shown = |state: &State| state.page()["channels"]["secrets"][0]["shown"].clone();
    let bullets = "•".repeat("a password".len());
    assert_eq!(shown(&app.state()), bullets);
    app.click("email-password-reveal");
    app.wait_for("the password", |state| shown(state) == "a password");
    app.click("email-password-reveal");
    app.wait_for("the bullets", |state| shown(state) == bullets);
    app.close();
}

/// Type `secret` in the field called `name`, the `at`th of the two, and wait until it was saved or refused.
fn keep_secret(app: &App, (name, at): (&str, usize), secret: &str) -> State {
    app.click(name);
    app.type_text(secret);
    app.wait_for("the secret", |state| {
        let shown = state.page()["channels"]["secrets"][at]["shown"].as_str();
        shown.is_some_and(|shown| shown.chars().count() == secret.len())
    });
    app.press(Key::Enter);
    app.wait_for("an answer", |state| {
        let secret = &state.page()["channels"]["secrets"][at];
        secret["saved"] == true || secret["error"].is_string()
    })
}

const BOTH: [(&str, usize); 2] = [("email-password", 0), ("telegram-token", 1)];

/// The credential store takes neither: the reason is under each, and what comes after it makes room.
#[test]
fn rendered_a_secret_that_cannot_be_saved_says_why_under_its_field() {
    let app = Found::Wrong.open();
    bring(&app, CHANNELS);
    for which in BOTH {
        let state = keep_secret(&app, which, "a secret");
        let said = &state.page()["channels"]["secrets"][which.1]["error"];
        let why = "Couldn't save it in Windows Credential Manager. The details are in the log.";
        assert_eq!(said, why);
    }
    assert_every_look(&app, "refused_secrets", Some(CHANNELS));
    app.close();
}

#[test]
fn rendered_what_was_just_saved_says_so_under_its_field() {
    let app = Found::New.open();
    bring(&app, CHANNELS);
    for which in BOTH {
        let state = keep_secret(&app, which, "a secret");
        assert_eq!(state.page()["channels"]["secrets"][which.1]["saved"], true);
    }
    assert_every_look(&app, "saved_secrets", Some(CHANNELS));
    app.close();
}

#[test]
fn rendered_the_telegram_chat_is_found_and_filled_in() {
    let app = Found::Used.open();
    bring(&app, CHANNELS);
    app.click("telegram-detect");
    let state = app.wait_for("the chat", |state| {
        state.page()["saved"]["telegram"]["chat_id"] == "4242"
    });
    assert_eq!(state.page()["channels"]["chat"], "4242");
    app.close();
}

/// While Telegram is asked its button is dimmed, and what is read of the secrets isn't there yet.
#[test]
fn rendered_while_telegram_is_asked_its_button_is_dimmed() {
    let app = Found::Held.open();
    bring(&app, CHANNELS);
    app.click("telegram-detect");
    let state = app.wait_for("the question", |state| {
        state.page()["channels"]["detecting"] == true
    });
    let secrets = &state.page()["channels"]["secrets"];
    assert_eq!(
        json!([secrets[0]["read"], secrets[1]["read"]]),
        json!([false, false])
    );
    assert_every_look(&app, "asking_channels", Some(CHANNELS));
    app.close();
}
