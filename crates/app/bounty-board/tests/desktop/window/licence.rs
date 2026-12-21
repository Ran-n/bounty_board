/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:29.910744
+ Revised: 	2026/12/21 12:37:02.374669
*/

//! The licence screen in the whole window: held instead of the tabs, shown even when started for the tray, and the
//! language and theme it follows; closed, it quits cleanly. The ported cases of `tests/ui/test_licence_view.py` that
//! need the window (the others are the shell's, in `ui/workspace`).

use super::{typed_in_the_search, with_tray};
use crate::{app, saved};
use bounty_board::demo::{TWISTS_ENV, revoking::REVOKE};
use bounty_board_licence::{LicenceKind, LicenceStatus, testing::KEY, words::words};
use bounty_board_ui_shared::harness::{App, Key, Seen, Show, State, TrayEntry};
use serde_json::Value;

fn screen(state: &State) -> &Value {
    &state.page()["lock"]
}

/// The app on a world without a licence, its first frame drawn.
fn locked() -> App {
    App::drawn(app().environment(TWISTS_ENV, "unlicensed"))
}

#[test]
fn test_unlicensed_the_window_holds_the_licence_screen() {
    let app = locked();
    let state = app.state();
    assert_eq!(state.page()["locked"], true);
    assert_eq!(
        state.page()["tabs"],
        serde_json::json!([]),
        "no tab is made"
    );
    assert!(screen(&state).is_object());
    assert!(state.page()["shown"].is_null());
    app.close();
}

#[test]
fn test_unlicensed_the_window_shows_even_when_started_for_the_tray() {
    let launch = app()
        .environment(TWISTS_ENV, "tray,unlicensed")
        .argument("--minimized");
    let app = App::start(launch);
    app.wait_for_log("started for the tray, but not licensed: showing the licence screen");
    app.wait_until(Seen::Shown);
    app.wait_for("the licence screen", |state| state.page()["locked"] == true);
    app.close();
}

#[test]
fn test_licensed_and_started_for_the_tray_the_window_stays_hidden() {
    let mut app = App::start(with_tray("").argument("--minimized"));
    app.wait_for_log("window ready hidden=true licensed=true");
    assert!(!app.shown(), "hidden from the start");
    assert!(app.is_running());
    app.tray().choose(TrayEntry::Open);
    app.wait_until(Seen::Shown);
    let state = app.wait_for("the tabs", |state| {
        state.frame() > 0 && state.page()["locked"] == false
    });
    assert_eq!(state.page()["tabs"].as_array().map(Vec::len), Some(8));
    app.close();
}

#[test]
fn test_activating_opens_the_tabs_and_lets_the_scheduler_run() {
    let app = locked();
    app.wait_for("the key field in use", |state| {
        screen(state)["focused"] == true
    });
    app.shortcut("end");
    app.type_text(KEY);
    app.wait_for("the key typed", |state| screen(state)["key"] == KEY);
    app.press(Key::Enter);
    let state = app.wait_for("the tabs", |state| state.page()["locked"] == false);
    assert!(screen(&state).is_null(), "the screen is gone");
    app.wait_for_log("site check finished ok=True");
    app.close();
}

#[test]
fn test_a_language_change_relabels_the_licence_screen() {
    let app = locked();
    let state = app.wait_for("the button drawn", |state| {
        state.label("activate").is_some()
    });
    assert_eq!(state.label("activate"), Some("Activate"));
    let english = screen(&state)["message"].clone();
    app.show(Show {
        language: Some("es"),
        ..Show::default()
    });
    let state = app.wait_for("Spanish", |state| {
        state.page()["language"] == "es" && state.label("activate") == Some("Activar")
    });
    assert_ne!(screen(&state)["message"], english, "said in Spanish");
    assert_eq!(state.page()["locked"], true);
    app.close();
}

/// gpui draws the screen again in the new theme's colours; what is typed in it stays.
#[test]
fn test_a_theme_change_rebuilds_the_licence_screen() {
    let app = locked();
    app.wait_for("the key field in use", |state| {
        screen(state)["focused"] == true
    });
    app.type_text("BRN-");
    app.wait_for("typed", |state| screen(state)["key"] == "BRN-");
    let before = app.state().frame();
    app.show(Show {
        theme: Some("nord"),
        ..Show::default()
    });
    let state = app.wait_for("drawn in Nord", |state| {
        state.page()["theme"] == "nord" && state.frame() > before
    });
    assert_eq!(screen(&state)["key"], "BRN-", "what was typed stays");
    assert_eq!(state.page()["locked"], true);
    app.close();
}

/// What the licence screen says of a revoked licence.
fn revoked() -> String {
    words().status_text(&LicenceStatus::of(LicenceKind::Revoked))
}

/// Have the licence server revoke the licence (`Twist::RevokedLater`), and wait for the licence screen to say so.
fn revoke(app: &App) -> State {
    std::fs::write(app.home().join(REVOKE), "").expect("the licence revoked");
    app.wait_for(
        "the licence screen saying the licence was revoked",
        |state| state.page()["locked"] == true && screen(state)["message"] == revoked().as_str(),
    )
}

/// The daily check finds the licence revoked: what is typed is saved first, and the licence screen comes back saying
/// why. Python's case of this name, on the whole app; the shell's part is `ui/workspace`'s test of the same name.
#[test]
fn test_a_licence_revoked_while_running_brings_the_screen_back() {
    let app = App::drawn(app().environment(TWISTS_ENV, "revoked-later"));
    typed_in_the_search(&app, "porto");
    let state = revoke(&app);
    assert!(state.page()["shown"].is_null(), "no tab is shown");
    assert_eq!(state.visible("tab-regionals"), None, "nor the rail");
    app.wait_for("the tabs' state saved", |_| {
        saved(app.home())["view"]["regionals"]["query"] == "porto"
    });
    app.wait_for_log("the licence no longer holds: showing the licence screen");
    app.close();
}

/// Hidden to the tray, the window shows itself to say why the alerts stopped.
#[test]
fn test_a_licence_revoked_while_in_the_tray_shows_the_window() {
    let mut app = App::drawn(with_tray(",revoked-later"));
    crate::tray::keep_in_tray(&app);
    app.post_close();
    app.wait_until(Seen::Hidden);
    revoke(&app);
    app.wait_until(Seen::Shown);
    app.tray().choose(TrayEntry::Quit);
    assert!(app.exit().success(), "{}", app.log());
}

#[test]
fn test_closing_from_the_licence_screen_quits_cleanly() {
    let mut app = locked();
    app.post_close();
    assert!(app.exit().success(), "{}", app.log());
    let log = app.log();
    assert!(
        log.contains("shutting down") && log.contains("Bounty Board exited code=0"),
        "{log}"
    );
    assert_eq!(app.errors(), "");
}
