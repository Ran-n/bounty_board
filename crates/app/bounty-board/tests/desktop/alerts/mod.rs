/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:49.724970
+ Revised: 	2026/12/21 09:20:03.934128
*/

//! The Alerts tab in the whole window, on the demo world: the alerts sent, newest first, an alert's words, "Mark all
//! read" with the header's badge, and a test alert, as a person uses them.

use super::{assert_every_look, on_tab};
use bounty_board::demo::outside::asked;
use bounty_board_ui_shared::harness::{App, State};
use serde_json::Value;
use std::path::Path;

/// The tab with the alerts read.
fn listed() -> App {
    let app = on_tab("alerts");
    app.wait_for("the alerts", |state| tab(state)["loaded"] == true);
    app
}

fn tab(state: &State) -> &Value {
    &state.page()["shown"]
}

/// The titles of the alerts, newest first.
fn titles(state: &State) -> Vec<String> {
    let entries = tab(state)["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let titles = entries.iter().filter_map(|entry| entry["title"].as_str());
    titles.map(str::to_owned).collect()
}

/// How many alerts the channel that is always on wrote down.
fn sent(home: &Path) -> usize {
    asked(home)
        .into_iter()
        .filter(|(port, _)| port == "sent")
        .count()
}

#[test]
fn rendered_the_alerts_tab_lists_the_alerts_sent() {
    let app = listed();
    let state = app.state();
    let titles = titles(&state);
    assert_eq!(titles.len(), 7);
    assert_eq!(
        titles[0],
        "PRODUCT CHANGED: STARTER DECK -SEA EMPERORS- [ST-30] - 30 Oct 2026"
    );
    assert_eq!(titles[6], "Watching 4 events, 3 upcoming tournaments");
    assert_eq!(state.page()["unread"], 7);
    assert_every_look(&app, "alerts/listed");
    app.close();
}

/// An alert opens in place to show its words.
#[test]
fn rendered_an_alert_opens_in_place() {
    let app = listed();
    app.click("alert-4-toggle");
    let state = app.wait_for("its words", |state| {
        let entries = tab(state)["entries"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        entries
            .iter()
            .any(|entry| entry["id"] == 4 && entry["open"] == true && entry["body"].is_string())
    });
    let body = tab(&state).to_string();
    assert!(body.contains("Bordeaux"), "{body}");
    assert_every_look(&app, "alerts/opened");
    app.close();
}

/// "Mark all read" empties the header's badge at once; a test alert is sent on the channels that are on and listed.
#[test]
fn rendered_mark_all_read_clears_the_badge_and_a_test_alert_is_sent() {
    let app = listed();
    app.click("alerts-mark-read");
    let state = app.wait_for("all read", |state| state.page()["unread"] == 0);
    assert!(state.visible("tab-alerts-badge").is_none(), "no badge left");
    let before = sent(app.home());
    app.click("alerts-send-test");
    // the list and the header's count are told in frames of their own: wait for both
    app.wait_for("the test alert listed and unread", |state| {
        titles(state).len() == 8 && state.page()["unread"] == 1
    });
    assert!(
        sent(app.home()) > before,
        "sent on the channel that is always on"
    );
    app.close();
}
