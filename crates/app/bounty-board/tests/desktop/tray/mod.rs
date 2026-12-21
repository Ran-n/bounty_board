/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:29.796534
+ Revised: 	2026/12/21 10:12:11.399095
*/

//! The tray icon (the demo's real one, `Twist::Tray`), the header's Hide to tray button, which hides the window whatever
//! the setting says, and "keep running in the tray": with the setting on, closing the window hides it and the app keeps
//! running; the icon's click brings it back, its Check now runs a check and its Quit ends the app the clean way. The
//! icon is clicked as the notification area does it: with the message Windows sends its window, posted.

use crate::{app, data::last_good_check, into_sight, saved};
use bounty_board::demo::{TWISTS_ENV, outside::asked};
use bounty_board_i18n::t;
use bounty_board_ui_shared::harness::{App, Seen, TrayEntry};

/// The app with the real tray icon, its first frame drawn.
fn with_tray() -> App {
    App::drawn(app().environment(TWISTS_ENV, "tray"))
}

/// The "keep running in the tray" switch, switched on in Settings.
pub fn keep_in_tray(app: &App) {
    app.click("tab-settings");
    app.wait_for("the Settings tab", |state| {
        state.page()["tab"] == "settings"
    });
    into_sight(app, ("settings", "system-close-to-tray"));
    app.click("system-close-to-tray");
    app.wait_for("close_to_tray saved as on", |_| {
        saved(app.home())["close_to_tray"] == true
    });
}

/// The shutdown's steps, each said in the log of a clean quit.
pub fn assert_quit_cleanly(app: &mut App) {
    let status = app.exit();
    let log = app.log();
    assert!(status.success(), "{status}; log:\n{log}");
    for step in [
        "quit requested",
        "tray icon stopped",
        "scheduler stopped",
        "Bounty Board exited code=0",
    ] {
        assert!(
            log.contains(step),
            "shutdown step missing from the log: {step}\n{log}"
        );
    }
    assert!(!app.shown(), "the window is gone");
}

#[test]
fn test_the_hide_button_hides_the_window_with_the_tray_setting_off() {
    let mut app = with_tray();
    assert_eq!(saved(app.home())["close_to_tray"], false);
    app.click("hide-to-tray");
    app.wait_until(Seen::Hidden);
    assert!(app.is_running(), "the app quit instead of hiding");
    assert!(
        app.log().contains("window hidden to the tray"),
        "{}",
        app.log()
    );
    app.tray().choose(TrayEntry::Open);
    app.wait_until(Seen::Shown);
    app.close();
}

#[test]
fn test_the_tray_setting_is_switched_on_from_settings() {
    let mut app = with_tray();
    keep_in_tray(&app);
    app.tray().choose(TrayEntry::Quit); // closing would only hide it now
    assert_quit_cleanly(&mut app);
}

#[test]
fn test_closing_the_window_hides_it_and_keeps_the_app_running() {
    let mut app = with_tray();
    keep_in_tray(&app);
    app.post_close();
    app.wait_until(Seen::Hidden);
    assert!(
        app.is_running(),
        "the app quit instead of staying in the tray"
    );
    app.wait_for_log("window closed: still running in the tray");
    app.tray().choose(TrayEntry::Quit);
    assert_quit_cleanly(&mut app);
}

/// The menu's words, in their order, as the app gave them to the icon.
#[test]
fn test_the_tray_menu_offers_open_check_now_and_quit() {
    let app = with_tray();
    app.tray().window(); // the icon is shown
    let shown = asked(app.home())
        .into_iter()
        .find(|(port, what)| port == "tray" && what["show"].is_array());
    let (_, shown) = shown.expect("the menu given to the icon");
    let labels = [t("tray.open"), t("tray.check"), t("tray.quit")];
    assert_eq!(shown["show"], serde_json::json!(labels));
    app.close();
}

#[test]
fn test_check_now_in_the_tray_menu_runs_a_check() {
    let app = with_tray();
    let before = last_good_check(app.home());
    app.tray().choose(TrayEntry::CheckNow);
    app.wait_for("a check from the tray, finished well", |_| {
        last_good_check(app.home()) > before
    });
    app.close();
}

#[test]
fn test_open_in_the_tray_menu_shows_a_hidden_window() {
    let app = with_tray();
    keep_in_tray(&app);
    app.post_close();
    app.wait_until(Seen::Hidden);
    app.tray().choose(TrayEntry::Open);
    app.wait_until(Seen::Shown);
    app.state(); // it answers again
    app.tray().choose(TrayEntry::Quit);
    let mut app = app;
    assert_quit_cleanly(&mut app);
}

#[test]
fn test_quit_in_the_tray_menu_ends_the_app_cleanly() {
    let mut app = with_tray();
    app.tray().choose(TrayEntry::Quit);
    assert_quit_cleanly(&mut app);
}
