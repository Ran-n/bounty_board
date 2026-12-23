/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.030054
+ Revised: 	2026/12/21 00:28:46.076838
*/

//! The All events tab in the whole window, on the demo world: what the official list holds, its filters, its order and
//! its search, as a person uses them, and all of it there again after a restart.

use super::{again, assert_every_look, on_tab, saved};
use bounty_board_ui_shared::harness::{App, Key, State};
use serde_json::{Value, json};

/// The tab with the official list read.
fn listed() -> App {
    let app = on_tab("events");
    app.wait_for("the events", |state| tab(state)["loaded"] == true);
    app
}

fn tab(state: &State) -> &Value {
    &state.page()["shown"]
}

/// The groups shown, with their cards' titles.
fn groups(state: &State) -> Value {
    tab(state)["groups"].clone()
}

#[test]
fn rendered_the_events_tab_lists_the_official_events() {
    let app = listed();
    let expected = json!([
        [
            "Coming up · 2",
            ["Treasure Cup December 2026", "Fest London"]
        ],
        [
            "On now · 2",
            ["Store Tournament Vol. 4", "Regionals Season 2"]
        ],
    ]);
    assert_eq!(groups(&app.state()), expected);
    assert_eq!(
        tab(&app.state())["badges"]["Fest London"],
        json!(["NEW", "Convention Event"])
    );
    assert_every_look(&app, "events/listed");
    app.close();
}

/// The order, the removed events and a level filter are saved as they change, the search when the field is left; the
/// next start shows the same list.
#[test]
fn rendered_the_events_filters_order_and_search_are_there_after_a_restart() {
    let app = listed();
    app.click("events-removed");
    app.wait_for("the removed events", |state| tab(state)["removed"] == true);
    app.click("events-order");
    let published = app.wait_for("the newest first", |state| {
        tab(state)["order"] == "published" && tab(state)["removed"] == true
    });
    let removed = json!(["Removed · 1", ["Treasure Cup August 2026"]]);
    assert_eq!(groups(&published)[1], removed);
    assert_every_look(&app, "events/published");
    app.click("events-level-convention");
    let picked = app.wait_for("no conventions", |state| {
        let picked = tab(state)["picked"].as_array().cloned().unwrap_or_default();
        !picked.is_empty() && !picked.contains(&json!("convention"))
    });
    let picked = tab(&picked)["picked"].clone();
    search_for(&app, "cup");
    let app = again(app);
    app.wait_for("the events", |state| tab(state)["loaded"] == true);
    let state = app.state();
    assert_eq!(state.page()["tab"], "events");
    let shown = tab(&state);
    assert_eq!(
        [&shown["order"], &shown["removed"], &shown["query"]],
        [&json!("published"), &json!(true), &json!("cup")]
    );
    assert_eq!(shown["picked"], picked);
    let cups = json!([
        ["Recently published · 1", ["Treasure Cup December 2026"]],
        ["Removed · 1", ["Treasure Cup August 2026"]],
    ]);
    assert_eq!(groups(&state), cups);
    app.close();
}

/// Type `text` in the search box and press Enter, then wait until it is saved.
fn search_for(app: &App, text: &str) {
    app.click("events-search");
    app.wait_for("the keyboard in the search box", |state| {
        tab(state)["searching"] == true
    });
    app.shortcut("end");
    app.type_text(text);
    app.press(Key::Enter);
    app.wait_for("the search", |state| tab(state)["query"] == text);
    app.wait_for("the search saved", |_| {
        saved(app.home())["view"]["events"]["query"] == text
    });
}
