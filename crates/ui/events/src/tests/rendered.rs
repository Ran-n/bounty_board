/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:50:33.961361
+ Revised: 	2026/12/21 00:28:46.428762
*/

//! The tab as it is drawn, clicked and typed in: the ported cases of `tests/desktop/test_events.py`, and its looks.

use super::pages::Found;
use bounty_board_ui_shared::harness::{App, Appearance, Key, Notches, State};
use serde_json::{Value, json};

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;
const CUP: &str = "event-https://example.test/events/cup.html";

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
            &format!("events_{state}_{look}"),
        );
    }
    app.resize(WIDE, 820.0);
    app.look("gruvbox", Appearance::Dark, "en");
}

/// The tab with its pages read.
fn listed() -> App {
    let app = Found::Listed.open();
    app.wait_for("the events", |state| state.page()["loaded"] == true);
    app
}

fn saved(app: &App, what: &str, value: &Value) -> State {
    app.wait_for(what, |state| state.page()["saved"][what] == *value)
}

/// The titles of the groups shown, with how many cards each has.
fn titles(state: &State) -> Vec<String> {
    let groups = state.page()["groups"].as_array().expect("the groups");
    let titles = groups
        .iter()
        .map(|group| group[0].as_str().expect("a title"));
    titles.map(str::to_owned).collect()
}

#[test]
fn rendered_events_soon_to_happen() {
    let app = listed();
    let expected = ["Coming up · 3", "On now · 2", "Over · 9"];
    assert_eq!(titles(&app.state()), expected);
    assert_every_look(&app, "soon");
    app.close();
}

#[test]
fn rendered_events_recently_published_and_removed() {
    let app = listed();
    app.click("events-removed");
    saved(&app, "show_removed", &json!(true));
    for level in ["regional", "store"] {
        app.click(&format!("events-level-{level}"));
    }
    app.click("events-order");
    let state = saved(&app, "order", &json!("published"));
    assert_eq!(titles(&state), ["Recently published · 3", "Removed · 1"]);
    assert_every_look(&app, "published");
    app.close();
}

#[test]
fn rendered_no_event_matches() {
    let app = listed();
    app.click("events-level-*");
    app.wait_for("nothing", |state| state.visible("events-nothing").is_some());
    assert_eq!(app.state().page()["nothing"], "No events match.");
    assert_every_look(&app, "no_match");
    app.close();
}

#[test]
fn rendered_no_events_yet() {
    let app = Found::Empty.open();
    app.wait_for("nothing", |state| state.visible("events-nothing").is_some());
    assert_eq!(app.state().page()["nothing"], "No events yet.");
    assert_every_look(&app, "empty");
    app.close();
}

#[test]
fn rendered_events_being_read() {
    let app = Found::Loading.open();
    assert_eq!(app.state().page()["loaded"], false);
    assert_every_look(&app, "loading");
    app.close();
}

/// Click in the search box, and wait until a frame was drawn with the keyboard in it.
fn search(app: &App, text: &str) {
    app.click("events-search");
    app.wait_for("the keyboard in the search box", |state| {
        state.page()["searching"] == true
    });
    app.shortcut("end");
    app.type_text(text);
}

#[test]
fn rendered_the_search_narrows_the_cards_and_is_saved() {
    let app = listed();
    let before = titles(&app.state());
    search(&app, "finals");
    app.wait_for("the query", |state| state.page()["query"] == "finals");
    assert_eq!(
        app.state().page()["saved"]["query"],
        "",
        "not at every letter"
    );
    app.press(Key::Enter);
    let state = saved(&app, "query", &json!("finals"));
    assert_eq!(titles(&state), ["Coming up · 1"]);
    assert!(state.visible(CUP).is_none());
    assert_every_look(&app, "searched");
    app.click("events-search-clear");
    app.wait_for("no query", |state| state.page()["query"] == "");
    app.press(Key::Enter);
    let state = saved(&app, "query", &json!(""));
    assert_eq!(titles(&state), before);
    app.close();
}

#[test]
fn rendered_show_removed_is_saved() {
    let app = listed();
    app.click("events-removed");
    let state = saved(&app, "show_removed", &json!(true));
    assert_eq!(
        titles(&state).last().map(String::as_str),
        Some("Removed · 2")
    );
    app.click("events-removed");
    let state = saved(&app, "show_removed", &json!(false));
    assert_eq!(titles(&state).len(), 3);
    app.close();
}

#[test]
fn rendered_the_order_button_switches_and_is_saved() {
    let app = listed();
    app.hover("events-order");
    app.wait_for("its hint", |state| {
        state.hints() == ["Click to order by: Recently published"]
    });
    app.click("events-order");
    let state = saved(&app, "order", &json!("published"));
    assert_eq!(titles(&state), ["Recently published · 14"]);
    app.hover("events-search");
    app.hover("events-order");
    app.wait_for("the other hint", |state| {
        state.hints() == ["Click to order by: Soon to happen"]
    });
    app.click("events-order");
    let state = saved(&app, "order", &json!("soon"));
    assert_eq!(titles(&state).len(), 3);
    app.close();
}

#[test]
fn rendered_a_level_chip_narrows_the_cards_and_is_saved() {
    let app = listed();
    app.click("events-level-regional");
    let rest = json!(["convention", "major", "official_shop", "store"]);
    let state = saved(&app, "levels", &rest);
    assert!(state.visible(CUP).is_none());
    app.click("events-level-regional");
    let state = saved(&app, "levels", &Value::Null);
    assert!(state.visible(CUP).is_some());
    app.close();
}

#[test]
fn rendered_a_card_opens_its_page_in_the_browser() {
    let app = listed();
    app.hover(CUP);
    let url = "https://example.test/events/cup.html";
    app.wait_for("its hint", |state| state.hints() == [url]);
    app.click(CUP);
    app.wait_for("the browser", |state| state.links() == [url]);
    app.close();
}

#[test]
fn rendered_a_badge_hints_since_when() {
    let app = listed();
    app.hover(&format!("{CUP}-0"));
    app.wait_for("its hint", |state| {
        state.hints() == ["First seen 04 Oct 2026 12:00"]
    });
    app.close();
}

#[test]
fn rendered_the_wheel_brings_the_last_cards_into_sight_and_another_list_starts_at_its_top() {
    const LAST: &str = "event-https://example.test/events/party-8.html";
    let app = listed();
    assert!(app.state().visible(LAST).is_none());
    app.wheel("events-list", Notches::Down(60));
    app.wait_for("the last card", |state| state.visible(LAST).is_some());
    app.click("events-level-major");
    app.wait_for("the first card", |state| state.visible(CUP).is_some());
    app.close();
}

/// The cards side by side are equally tall, and as many as the window has room for.
#[test]
fn rendered_cards_stand_side_by_side_where_there_is_room() {
    let app = listed();
    let columns = |width: f32, count: usize| {
        app.resize(width, 820.0);
        app.wait_for("the cards", |state| state.page()["columns"] == count)
    };
    let side = "event-https://example.test/events/side.html";
    let state = columns(WIDE, 2);
    let place = |state: &State, name: &str| state.whole(name).expect("drawn");
    let (cup, beside) = (place(&state, side), place(&state, CUP));
    assert!((cup.top - beside.top).abs() < 1.0 && (cup.height - beside.height).abs() < 1.0);
    let state = columns(NARROW, 1);
    assert!(place(&state, side).left == place(&state, CUP).left);
    columns(1400.0, 3);
    app.close();
}
