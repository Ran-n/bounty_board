/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.519574
+ Revised: 	2026/12/23 01:37:55.355019
*/

//! Posted input reaches gpui's elements.

use super::probe;
use bounty_board_ui_shared::harness::{App, Appearance, Key, Notches, State};

fn focused_field() -> App {
    let app = probe::open();
    app.click("field");
    app.wait_for("the field's focus", |state| state.page()["focused"] == true);
    app
}

#[test]
fn rendered_a_posted_click_reaches_the_element_under_it() {
    let app = probe::open();
    assert_eq!(app.state().page()["clicks"], 0);
    app.click("button");
    app.wait_for("one click", |state| state.page()["clicks"] == 1);
    app.click("button");
    app.wait_for("a second click", |state| state.page()["clicks"] == 2);
    app.close();
}

/// A click aims where the element is once the pointer is there, not where it was in the frame its place was read in.
#[test]
fn regression_a_click_reaches_an_element_that_moved_in_the_frame_after_its_place_was_read() {
    let app = probe::untouched();
    let before = app.state().visible("skittish").expect("in sight");
    app.click("skittish");
    let state = app.wait_for("the click", |state| state.page()["skittish_clicks"] == 1);
    let after = state.visible("skittish").expect("in sight");
    assert!(
        after.left > before.left + 300.0,
        "it went away: {before:?} → {after:?}"
    );
    app.close();
}

#[test]
fn rendered_posted_typing_reaches_the_focused_field_letters_beyond_ascii_included() {
    let app = focused_field();
    let typed = "Eneas ñandú 日本 🏴‍☠️";
    app.type_text(typed);
    app.wait_for("the typed text", |state| state.page()["text"] == typed);
    app.close();
}

#[test]
fn rendered_typing_with_no_field_focused_goes_nowhere() {
    let app = probe::open();
    app.type_text("lost");
    app.click("button"); // posted after the text, so once it has arrived the text has too
    let state = app.wait_for("the click", |state| state.page()["clicks"] == 1);
    assert_eq!(state.page()["text"], "");
    app.close();
}

#[test]
fn rendered_posted_keys_and_driver_shortcuts_reach_the_focused_element() {
    let app = focused_field();
    app.press(Key::Enter);
    app.press(Key::Down);
    let pressed = |keys: &[&str]| {
        let expected = serde_json::json!(keys);
        move |state: &State| state.page()["keys"] == expected
    };
    app.wait_for("both keys", pressed(&["enter", "down"]));
    app.shortcut("ctrl-a");
    app.wait_for("the shortcut", pressed(&["enter", "down", "ctrl-a"]));
    app.close();
}

#[test]
fn rendered_a_posted_wheel_turn_scrolls_the_list_under_it_both_ways() {
    let app = probe::open();
    let scrolled = |state: &State| state.page()["scrolled"].as_f64().expect("a number");
    let start = app.state();
    assert!(start.visible("line-0").is_some() && start.visible("line-59").is_none());
    assert!(start.whole("line-59").is_some(), "drawn out of sight");
    app.wheel("list", Notches::Down(1));
    let down = app.wait_for("the list moved down", |state| scrolled(state) > 0.0);
    app.wheel("list", Notches::Down(100));
    app.wait_for("the last line", |state| state.visible("line-59").is_some());
    assert!(app.state().visible("line-0").is_none(), "it scrolled away");
    app.wheel("list", Notches::Up(100));
    app.wait_for("the first line", |state| scrolled(state) < scrolled(&down));
    app.close();
}

/// A look is drawn by the time `look` returns, also while frames keep coming: one drawn before the look was handed
/// over doesn't count.
#[test]
fn rendered_a_new_look_is_drawn_when_look_returns_while_frames_keep_coming() {
    let app = probe::open();
    app.click("spin");
    for (appearance, dark) in [(Appearance::Light, false), (Appearance::Dark, true)].repeat(10) {
        app.look("gruvbox", appearance, "en");
        assert_eq!(app.state().page()["dark"], dark, "{appearance:?}");
    }
    app.close();
}
