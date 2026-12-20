/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.764911
+ Revised: 	2026/12/20 11:59:39.750145
*/

//! Going round the controls with Tab, and the ring that shows which has the keyboard.

use super::frame::assert_every_look;
use bounty_board_ui_shared::harness::{App as Harness, Key};
use serde_json::json;

#[test]
fn rendered_tab_goes_round_the_controls_in_the_order_drawn_with_a_ring() {
    let app = Harness::page("buttons::the_page");
    for _ in 0..2 {
        app.press(Key::Tab);
    }
    assert_every_look(&app, "focus_ring");
    app.press(Key::Enter);
    let pressed = |names: &[&str]| {
        app.wait_for("the press", |state| state.page()["pressed"] == json!(names));
    };
    pressed(&["secondary"]);
    app.shortcut("shift-tab");
    app.press(Key::Space);
    pressed(&["secondary", "primary"]);
    // Past the disabled ones: the five kinds, then the plain five, then the first icon.
    for _ in 0..10 {
        app.press(Key::Tab);
    }
    app.press(Key::Enter);
    pressed(&["secondary", "primary", "refresh"]);
    app.close();
}

#[test]
fn rendered_tab_scrolls_to_a_control_out_of_sight() {
    let app = Harness::page("buttons::the_page");
    app.resize(760.0, 300.0);
    let hidden = app.state();
    assert!(hidden.visible("say-failed").is_none(), "{hidden:?}");
    app.shortcut("shift-tab");
    let state = app.wait_for("the last control", |state| {
        state.visible("say-failed") == state.whole("say-failed")
    });
    assert!(state.visible("primary").is_none(), "{state:?}");
    app.close();
}

#[test]
fn rendered_a_list_opened_with_the_keyboard_gives_it_back() {
    let app = Harness::page("choices::the_page");
    app.click("segments-soon"); // before the first dropdown
    app.press(Key::Tab);
    app.press(Key::Tab);
    app.press(Key::Enter);
    app.wait_for("the list", |state| state.visible("language-en").is_some());
    app.press(Key::Escape);
    app.wait_for("it closed", |state| state.whole("language-en").is_none());
    app.press(Key::Space);
    app.wait_for("open again", |state| state.visible("language-en").is_some());
    app.press(Key::Tab);
    app.wait_for("it closed", |state| state.whole("language-en").is_none());
    app.close();
}
