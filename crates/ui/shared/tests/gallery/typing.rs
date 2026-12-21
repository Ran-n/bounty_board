/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.943909
+ Revised: 	2026/12/21 12:30:09.422179
*/

//! What the keyboard, the clipboard and the pointer do in a field.

use super::{fields::open, frame::assert_every_look};
use bounty_board_ui_shared::harness::{App as Harness, Key};
use serde_json::{Value, json};

/// The place of each field in the page's `focused`.
const NAME: u64 = 0;
const EMPTY: u64 = 1;
const SEARCH: u64 = 2;
const SECRET: u64 = 3;
const HOST: u64 = 6;
const PORT: u64 = 7;

fn shows(app: &Harness, what: &str, value: &Value) {
    app.wait_for(&format!("{what} = {value}"), |state| {
        state.page()[what] == *value
    });
}

/// Click the field `name` and wait until it takes characters.
fn focus(app: &Harness, name: &str, place: u64) {
    app.click(name);
    shows(app, "focused", &json!(place));
}

#[test]
fn rendered_typing_replaces_the_selection_and_can_be_undone() {
    let app = open();
    focus(&app, "empty", EMPTY);
    app.type_text("Vigo, España 🎴");
    shows(&app, "empty", &json!("Vigo, España 🎴"));
    app.press(Key::Backspace);
    shows(&app, "empty", &json!("Vigo, España "));
    app.shortcut("ctrl-backspace");
    shows(&app, "empty", &json!("Vigo, "));
    app.shortcut("ctrl-a");
    app.type_text("Lugo");
    shows(&app, "empty", &json!("Lugo"));
    app.press(Key::Home);
    app.press(Key::Delete);
    shows(&app, "empty", &json!("ugo"));
    for _ in 0..20 {
        app.shortcut("ctrl-z");
    }
    shows(&app, "empty", &json!(""));
    app.shortcut("ctrl-y");
    app.wait_for("something back", |state| state.page()["empty"] != "");
    app.close();
}

#[test]
fn rendered_copy_cut_and_paste_use_the_clipboard() {
    let app = open();
    focus(&app, "name", NAME);
    app.shortcut("ctrl-a");
    app.shortcut("ctrl-c");
    app.wait_for("the copy", |state| {
        state.clipboard() == Some("Ana María 🎴 Pérez")
    });
    app.shortcut("end"); // not a posted key, which the next shortcut could overtake
    app.shortcut("ctrl-shift-left");
    app.shortcut("ctrl-x");
    shows(&app, "name", &json!("Ana María 🎴 "));
    app.wait_for("the cut", |state| state.clipboard() == Some("Pérez"));
    app.set_clipboard("two\r\nlines");
    app.shortcut("ctrl-v");
    app.wait_for("one line of it", |state| {
        let name = state.page()["name"].as_str().unwrap_or_default();
        name.starts_with("Ana María 🎴 two") && name.ends_with("lines") && !name.contains('\n')
    });
    app.close();
}

#[test]
fn rendered_a_secret_shows_bullets_is_never_copied_and_can_be_revealed() {
    let app = open();
    focus(&app, "secret", SECRET);
    app.set_clipboard("mine");
    app.shortcut("ctrl-a");
    app.shortcut("ctrl-c");
    app.shortcut("ctrl-x");
    shows(&app, "secret", &json!("open sesame"));
    assert_eq!(app.state().clipboard(), Some("mine"));
    shows(&app, "secret_shown", &json!("•".repeat(11)));
    app.click("secret-reveal");
    shows(&app, "secret_shown", &json!("open sesame"));
    app.click("secret-reveal");
    shows(&app, "secret_shown", &json!("•".repeat(11)));
    app.close();
}

#[test]
fn rendered_the_pointer_places_the_caret_and_selects() {
    let app = open();
    focus(&app, "name", NAME);
    let place = app.state().whole("name").expect("drawn");
    let (start, middle) = (place.left + 12.0, place.top + place.height / 2.0);
    app.drag((start, middle), (place.left + place.width - 20.0, middle));
    shows(&app, "name_selected", &json!("Ana María 🎴 Pérez"));
    app.type_text("Eva");
    shows(&app, "name", &json!("Eva"));
    app.click_at((start - 8.0, middle));
    app.type_text("¡");
    shows(&app, "name", &json!("¡Eva"));
    app.close();
}

/// The selection stopped as soon as the pointer left the box: dragging down and to the left selected nothing.
#[test]
fn regression_a_drag_that_leaves_the_field_goes_on_selecting() {
    let app = open();
    let text = |app: &Harness| {
        let state = app.state();
        state.page()["port"]["text"]
            .as_str()
            .map(str::to_owned)
            .expect("text")
    };
    focus(&app, "port", PORT);
    app.shortcut("ctrl-a");
    app.type_text("12345678");
    app.wait_for("the text", |state| {
        state.page()["port"]["text"] == "12345678"
    });
    let place = app.state().whole("port").expect("drawn");
    // After the 5: a digit of this font is about 7 px wide, after 11 px of edge and padding.
    let from = (
        place.left + 11.0 + 5.0 * 7.0,
        place.top + place.height / 2.0,
    );
    app.drag(from, (from.0 - 60.0, from.1 + 160.0));
    app.wait_for("all before it selected", |state| {
        state.page()["port"]["selected"] == "12345"
    });
    app.type_text("x");
    app.wait_for("all before it replaced", |_| text(&app) == "x678");
    app.close();
}

/// What is past the edge could not be selected with the pointer at all.
#[test]
fn regression_a_selection_pulled_past_the_edge_goes_on_to_the_end_of_the_text() {
    let app = open();
    app.resize(760.0, 820.0);
    focus(&app, "empty", EMPTY);
    let long = "A long place name, ".repeat(6);
    app.type_text(&long);
    shows(&app, "empty", &json!(long));
    let place = app.state().whole("empty").expect("drawn");
    let (right, middle) = (
        place.left + place.width - 14.0,
        place.top + place.height / 2.0,
    );
    let outside = (place.left - 10.0, middle + 90.0);
    app.hold((right, middle), outside);
    app.wait_for("all of it selected", |_| {
        app.shortcut("ctrl-c");
        let state = app.state();
        let copied = state.clipboard().unwrap_or_default();
        long.starts_with(copied) && copied.len() > long.len() - 3
    });
    app.release(outside);
    app.hover_at((right, middle)); // let go: the pointer selects no more
    app.type_text("x");
    app.wait_for("what replaced it", |state| {
        let text = state.page()["empty"].as_str().unwrap_or_default();
        text.starts_with('x') && text.len() < 5
    });
    app.close();
}

#[test]
fn rendered_a_disabled_field_takes_nothing() {
    let app = open();
    app.click("off");
    app.type_text("x");
    focus(&app, "empty", EMPTY);
    assert_eq!(app.state().page()["off"], "ana");
    app.close();
}

#[test]
fn rendered_the_search_box_saves_when_left_or_submitted_and_reports_each_change() {
    let app = open();
    focus(&app, "search", SEARCH);
    app.press(Key::End);
    app.type_text("s");
    shows(&app, "heard", &json!(["Changed"]));
    app.press(Key::Enter);
    shows(&app, "heard", &json!(["Changed", "Submitted"]));
    app.click("empty");
    shows(&app, "heard", &json!(["Changed", "Submitted", "Left"]));
    app.click("search-clear");
    shows(&app, "search", &json!(""));
    shows(&app, "focused", &json!(SEARCH));
    assert!(
        app.state().whole("search-clear").is_none(),
        "nothing to clear"
    );
    app.close();
}

#[test]
fn rendered_a_saving_field_saves_once_when_left_and_says_so() {
    let app = open();
    focus(&app, "host", HOST);
    app.shortcut("ctrl-a");
    app.type_text("smtp.example.test");
    app.wait_for("the text", |state| {
        state.page()["host"]["text"] == "smtp.example.test"
    });
    assert_eq!(
        app.state().page()["saved"],
        json!([]),
        "not while it is typed"
    );
    app.press(Key::Tab);
    let state = app.wait_for("saved", |state| state.page()["host"]["saved"] == true);
    assert_eq!(state.page()["saved"], json!(["smtp.example.test"]));
    app.close();
}

#[test]
fn rendered_a_number_field_refuses_what_is_no_number_and_says_the_range() {
    let app = open();
    focus(&app, "port", PORT);
    app.shortcut("ctrl-a");
    app.type_text("70000");
    app.press(Key::Enter);
    let state = app.wait_for("the refusal", |state| {
        state.page()["port"]["error"].is_string()
    });
    assert_eq!(
        state.page()["port"]["text"],
        "70000",
        "what was typed stays"
    );
    assert_every_look(&app, "field_refused");
    app.shortcut("ctrl-a");
    app.type_text("465");
    app.press(Key::Enter);
    app.wait_for("saved", |state| state.page()["port"]["saved"] == true);
    shows(&app, "saved", &json!(["465"]));
    app.close();
}

/// Hiding a tab or quitting must not lose what is in the field in use.
#[test]
fn rendered_a_click_on_nothing_leaves_the_field() {
    let app = open();
    focus(&app, "host", HOST);
    app.press(Key::End);
    app.type_text("x");
    app.wait_for("the text", |state| {
        state.page()["host"]["text"] == "mail.example.testx"
    });
    app.click_at((1100.0, 790.0));
    shows(&app, "saved", &json!(["mail.example.testx"]));
    app.close();
}

#[test]
fn rendered_a_long_text_scrolls_to_keep_the_caret_in_sight() {
    let app = open();
    focus(&app, "empty", EMPTY);
    app.type_text(&"A long place name, ".repeat(6));
    app.wait_for("the text", |state| {
        state.page()["empty"]
            .as_str()
            .is_some_and(|text| text.len() == 19 * 6)
    });
    assert_every_look(&app, "field_scrolled");
    app.close();
}

/// The caret stays where it was, and the field went on showing that place: the end of what was typed, or of a saved
/// value longer than its field, whose first letters were cut off.
#[test]
fn regression_a_long_text_shows_its_start_while_nobody_types_in_it() {
    let app = open();
    focus(&app, "empty", EMPTY);
    let long = "A long place name, ".repeat(6);
    app.type_text(&long);
    shows(&app, "empty", &json!(long));
    app.click_at((1100.0, 790.0));
    shows(&app, "focused", &Value::Null);
    assert_every_look(&app, "field_long");
    let place = app.state().whole("empty").expect("drawn");
    app.click_at((place.left + 12.0, place.centre().1)); // on the first letter seen
    shows(&app, "focused", &json!(EMPTY));
    app.type_text("x");
    shows(&app, "empty", &json!(format!("x{long}")));
    app.close();
}
