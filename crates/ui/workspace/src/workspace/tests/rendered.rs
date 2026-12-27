/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.420193
+ Revised: 	2026/12/27 12:16:13.518781
*/

//! The window's frame as it is drawn, and as it answers posted clicks, keys and its cross.

use super::pages::{Found, MAIL_SERVER, SAVED};
use bounty_board_ui_shared::{
    harness::{App, Appearance, HWND, Key, Show, State},
    tab::TabId,
};
use std::path::Path;
use windows_sys::Win32::{Foundation::FALSE, UI::WindowsAndMessaging::IsWindowVisible};

/// The window as it opens, and as narrow as it goes.
const USUAL: f32 = 1180.0;
const NARROW: f32 = 760.0;
/// All there is while the app isn't licensed: the language in the corner, and the (empty) licence screen.
const LOCKED: [&str; 3] = ["language", "locked-bar", "nothing-yet"];

fn assert_looks(app: &App, name: &str) {
    app.assert_looks(env!("CARGO_MANIFEST_DIR"), name);
}

/// The window in both looks and at both widths, and in the language with the longest words at the narrower.
fn assert_every_look(app: &App, name: &str) {
    let looks = [
        ("dark", Appearance::Dark, USUAL, "en"),
        ("light", Appearance::Light, USUAL, "en"),
        ("narrow_dark", Appearance::Dark, NARROW, "en"),
        ("narrow_light", Appearance::Light, NARROW, "en"),
        ("narrow_spanish", Appearance::Dark, NARROW, "es"),
    ];
    for (look, appearance, width, language) in looks {
        app.show(Show {
            appearance: Some(appearance),
            width: Some(width),
            language: Some(language),
            ..Show::default()
        });
        assert_looks(app, &format!("{name}_{look}"));
    }
}

fn visible(window: HWND) -> bool {
    // SAFETY: asked of the window of a process this test started; a window that is gone isn't visible.
    unsafe { IsWindowVisible(window) != FALSE }
}

/// What the settings hold of the Tournaments tab, once they were changed.
fn saved(app: &App) -> Option<String> {
    std::fs::read_to_string(app.home().join(SAVED)).ok()
}

/// The theme, on which the page called `Locked` is licensed.
fn pick(app: &App, theme: &str) {
    app.show(Show {
        theme: Some(theme),
        ..Show::default()
    });
}

fn open(app: &App, tab: TabId) -> State {
    app.click(&format!("tab-{}", tab.key()));
    app.wait_for("the tab", |state| state.page()["tab"] == tab.key())
}

#[test]
fn rendered_the_frame_looks_right() {
    let app = Found::Quiet.open();
    assert_every_look(&app, "frame");
    app.close();
}

#[test]
fn rendered_the_frame_at_work_looks_right() {
    let app = Found::Busy.open();
    assert_every_look(&app, "busy");
    app.close();
}

#[test]
fn rendered_the_frame_in_trouble_looks_right() {
    let app = Found::Trouble.open();
    assert_every_look(&app, "trouble");
    app.close();
}

#[test]
fn rendered_the_rail_opens_every_tab() {
    let app = Found::Quiet.open();
    for tab in TabId::ALL.into_iter().rev() {
        let state = open(&app, tab);
        let place = state.visible("told").expect("the tab is drawn");
        assert!(place.left > 100.0, "beside the rail: {place:?}");
        assert_eq!(
            state.page()["shown"]["refreshed"],
            1 + u64::from(tab == TabId::Regionals)
        );
    }
    app.close();
}

#[test]
fn rendered_check_now_asks_once_and_dims() {
    let app = Found::Quiet.open();
    assert!(app.state().visible("at-work").is_none());
    app.click("check-now");
    let state = app.wait_for("the check", |state| state.visible("at-work").is_some());
    let header = &state.page()["header"];
    assert_eq!(header["status"], "Checking for events…");
    assert_eq!(header["may_check"], false);
    app.close();
}

/// Words, colours and keys: what a tab holds stays while the window turns to another language.
#[test]
fn test_a_language_change_rebuilds_the_window_in_place() {
    let app = Found::Quiet.open();
    open(&app, TabId::Events);
    app.press(Key::Right);
    app.wait_for("the key", |state| state.page()["shown"]["keys"] == "right");
    let before = app.state();
    assert_eq!(before.page()["title"], "All events");
    let after = app.show(Show {
        language: Some("es"),
        ..Show::default()
    });
    assert_eq!(after.page()["title"], "Eventos");
    assert_ne!(after.page()["tabs"], before.page()["tabs"]);
    let shown = &after.page()["shown"];
    assert_eq!(
        (&shown["made"], &shown["keys"]),
        (&1.into(), &"right".into())
    );
    assert_eq!(after.page()["tab"], "events");
    app.close();
}

#[test]
fn test_a_language_change_keeps_unsaved_ui_state() {
    let app = Found::Quiet.open();
    app.press(Key::Right);
    app.wait_for("the key", |state| state.page()["shown"]["keys"] == "right");
    open(&app, TabId::Alerts);
    app.show(Show {
        language: Some("fr"),
        ..Show::default()
    });
    let state = open(&app, TabId::Regionals);
    assert_eq!(state.page()["shown"]["keys"], "right");
    app.close();
}

#[test]
fn test_the_window_is_built_in_the_language_in_use() {
    let app = Found::Tray.open();
    let state = app.state();
    assert_eq!(state.page()["language"], "es");
    assert_eq!(state.page()["title"], "Torneos");
}

/// A map, a home, the updates and a check, each asked by a tab's own button.
#[test]
fn rendered_the_window_does_what_a_tab_asks() {
    let app = Found::Quiet.open();
    app.click("ask-map");
    app.wait_for("the map", |state| state.page()["tab"] == "map");
    for (button, words) in [("ask-map-unknown", "venue"), ("ask-map-store", "store")] {
        let before = app.state().links().len();
        app.click(button);
        let state = app.wait_for("Google Maps", |state| state.links().len() > before);
        assert!(state.links()[before].contains("google.com/maps"));
        let messages = state.messages();
        let (_, said) = messages.last().expect("a message");
        assert!(said.contains(words), "{said}");
    }
    app.click("ask-updates");
    app.wait_for("Settings", |state| state.page()["tab"] == "settings");
    app.click("ask-home");
    app.wait_for("the map", |state| state.page()["tab"] == "map");
    app.click("ask-check");
    app.wait_for("the check", |state| {
        state.page()["header"]["at_work"] == true
    });
    app.close();
}

/// The button, and the cross when the setting says so: the window is put away, saved, and the app still runs.
#[test]
fn test_header_has_hide_button_when_given() {
    let app = Found::Quiet.open();
    let window = app.window();
    assert!(app.state().visible("hide-to-tray").is_some() && visible(window));
    app.press(Key::Right);
    app.click("hide-to-tray");
    app.wait_for("the window away", |_| !visible(window));
    assert_eq!(saved(&app).as_deref(), Some("right"));
}

#[test]
fn rendered_the_cross_puts_the_window_into_the_tray() {
    let app = Found::Tray.open();
    let window = app.window();
    app.press(Key::Right);
    app.post_close();
    app.wait_for("the window away", |_| !visible(window));
    assert_eq!(saved(&app).as_deref(), Some("right"));
}

/// `text` typed in the Settings tab's field, which is still in use and has saved nothing.
fn type_a_mail_server(app: &App, text: &str) {
    open(app, TabId::Settings);
    app.click("mail-server");
    app.wait_for("the caret", |state| state.page()["shown"]["typing"] == true);
    app.type_text(text);
    app.wait_for("the text", |state| state.page()["shown"]["typed"] == text);
    assert_eq!(mail_server(app.home()), "", "not while it is typed");
}

fn mail_server(home: &Path) -> String {
    std::fs::read_to_string(home.join(MAIL_SERVER)).expect("the settings were changed")
}

/// What was typed and not left yet was lost, without a word, when the window was closed, put away, or another tab or
/// the licence screen took the field's place.
#[test]
fn regression_closing_the_window_saves_what_is_being_typed() {
    let app = Found::Quiet.open();
    type_a_mail_server(&app, "smtp.example.test");
    let home = app.close_and_keep();
    assert_eq!(mail_server(home.path()), "smtp.example.test");
}

#[test]
fn regression_putting_the_window_away_saves_what_is_being_typed() {
    let app = Found::Tray.open();
    let window = app.window();
    type_a_mail_server(&app, "smtp.example.test");
    app.post_close();
    app.wait_for("the window away", |_| !visible(window));
    assert_eq!(mail_server(app.home()), "smtp.example.test");
}

#[test]
fn regression_another_tab_opened_by_the_app_saves_what_is_being_typed() {
    let app = Found::Quiet.open();
    type_a_mail_server(&app, "smtp.example.test");
    app.show(Show {
        tab: Some("map"),
        ..Show::default()
    });
    assert_eq!(app.state().page()["tab"], "map");
    assert_eq!(mail_server(app.home()), "smtp.example.test");
    let state = open(&app, TabId::Settings);
    assert_eq!(state.page()["shown"]["typed"], "smtp.example.test");
    app.close();
}

#[test]
fn regression_a_licence_that_stops_holding_saves_what_is_being_typed() {
    let app = Found::Locked.open();
    pick(&app, "nord");
    app.wait_for("the tabs", |state| state.visible("tab-map").is_some());
    type_a_mail_server(&app, "smtp.example.test");
    pick(&app, "gruvbox");
    app.wait_for("the licence screen", |state| state.names() == LOCKED);
    assert_eq!(mail_server(app.home()), "smtp.example.test");
    app.close();
}

/// A licence that stops holding saves the tabs, hides them and brings the window back from the tray to say why; the
/// same tabs return with it.
#[test]
fn rendered_the_licence_screen_stands_alone_until_the_app_is_licensed() {
    let app = Found::Locked.open();
    let window = app.window();
    let locked = app.state();
    assert_eq!(locked.page()["locked"], true);
    assert_eq!(locked.names(), LOCKED);
    pick(&app, "nord");
    app.wait_for("the tabs", |state| state.visible("tab-map").is_some());
    app.press(Key::Right);
    app.click("hide-to-tray");
    app.wait_for("the window away", |_| !visible(window));
    pick(&app, "gruvbox");
    app.wait_for("the licence screen", |state| {
        state.names() == LOCKED && visible(window)
    });
    assert_eq!(saved(&app).as_deref(), Some("right"));
    pick(&app, "nord");
    let state = app.wait_for("the tabs", |state| state.visible("tab-map").is_some());
    let shown = &state.page()["shown"];
    assert_eq!(
        (&shown["made"], &shown["keys"]),
        (&1.into(), &"right".into())
    );
    app.close();
}

#[test]
fn test_the_real_monitor_list_is_never_a_crash() {
    let app = Found::Quiet.open();
    let screens = app.state().page()["shown"]["screens"].as_u64();
    assert!(screens.is_some_and(|screens| screens > 0), "{screens:?}");
    app.close();
}
