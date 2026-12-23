/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.030054
+ Revised: 	2026/12/23 08:43:47.672942
*/

//! The Settings tab in the whole window, on the demo world: the ported cases of `tests/desktop/test_settings.py` (each
//! kind of control saves as it is changed, the theme recolours the window, the language relabels it and the tray),
//! and what is typed when the app quits.

mod quitting;
mod updates;

use super::{assert_every_look, assert_every_look_at, on_tab, saved};
use bounty_board::demo::{SHOWN_FOLDER, outside::asked};
use bounty_board_i18n::Translator;
use bounty_board_ui_shared::harness::{App, State};
use serde_json::{Value, json};
use std::path::Path;

/// Scroll the page down until `name` is whole in sight.
fn into_sight(app: &App, name: &str) -> State {
    super::into_sight(app, ("settings", name))
}

/// Click `name`, and wait for `expected` at `place` in the settings file.
fn click_saves(app: &App, name: &str, (place, expected): (&str, &Value)) {
    into_sight(app, name);
    app.click(name);
    app.wait_for(name, |_| saved(app.home()).pointer(place) == Some(expected));
}

/// What the made-up PC was asked on `port`.
fn asked_of(home: &Path, port: &str) -> Vec<Value> {
    let asked = asked(home).into_iter();
    asked
        .filter(|(on, _)| on == port)
        .map(|(_, what)| what)
        .collect()
}

#[test]
fn rendered_the_settings_tab_shows_where_you_are_and_what_you_follow() {
    let app = on_tab("settings");
    // The favourite's name comes with the stores the tab reads after it opens; until then it shows as "Store 7"
    // (a capture on a busy PC once caught that).
    let state = app.wait_for("the favourite's name", |state| {
        state.page()["shown"]["favourites"] == json!(["Dragon Cards"])
    });
    let settings = &state.page()["shown"];
    assert_eq!(settings["warning"], Value::Null);
    assert_eq!(settings["language"], "en");
    assert_every_look(&app, "settings/top");
    app.close();
}

/// The System section shows the demo's own data folder, never this PC's.
#[test]
fn rendered_the_system_section_shows_the_data_folder_and_the_switches() {
    let app = on_tab("settings");
    into_sight(&app, "system-save-diagnostics");
    let state = app.state();
    assert_eq!(state.page()["shown"]["system"]["data_folder"], SHOWN_FOLDER);
    let bring = |app: &App| drop(into_sight(app, "system-save-diagnostics"));
    assert_every_look_at(&app, "settings/system", bring);
    app.close();
}

#[test]
fn test_a_followed_region_chip_is_saved() {
    let app = on_tab("settings");
    let both = json!(["Europe", "Oceania", "North America"]);
    click_saves(&app, "region-north-america", ("/regions", &both));
    let before = json!(["Europe", "Oceania"]);
    click_saves(&app, "region-north-america", ("/regions", &before));
    app.close();
}

#[test]
fn test_the_store_lookup_switch_is_saved() {
    let app = on_tab("settings");
    click_saves(&app, "stores-enabled", ("/stores/enabled", &json!(false)));
    click_saves(&app, "stores-enabled", ("/stores/enabled", &json!(true)));
    app.close();
}

#[test]
fn test_clearing_home_is_saved() {
    let app = on_tab("settings");
    click_saves(&app, "home-clear", ("/home/latitude", &Value::Null));
    app.close();
}

/// The switch changes the log the app is writing, and says so in it: its own lines at DEBUG are written from then on.
#[test]
fn test_the_detailed_log_switch_is_saved() {
    let app = on_tab("settings");
    let first = app.log();
    assert!(!first.contains("[DEBUG   ]"), "INFO at first");
    assert!(
        !first.contains("detailed log"),
        "no change at start: {first}"
    );
    click_saves(&app, "system-detailed-log", ("/debug_log", &json!(true)));
    app.wait_for_log("detailed log on");
    app.click("check-now");
    app.wait_for("a detailed line", |_| {
        let log = app.log();
        let after = log
            .split("detailed log on")
            .nth(1)
            .unwrap_or_default()
            .to_owned();
        after.contains("[DEBUG   ]")
    });
    click_saves(&app, "system-detailed-log", ("/debug_log", &json!(false)));
    app.wait_for("the switch off, after it was on", |_| {
        let log = app.log();
        let after = log.split("detailed log on").nth(1).unwrap_or_default();
        after.contains("detailed log off")
    });
    assert_eq!(app.log().matches("detailed log on").count(), 1, "said once");
    app.close();
}

/// With `LOG_LEVEL` set the switch is out of use and says why: the level stays the one asked for.
#[test]
fn test_the_detailed_log_switch_leaves_a_level_from_the_environment_alone() {
    let launch = super::app().environment("LOG_LEVEL", "WARNING");
    let app = App::drawn(launch);
    app.click("tab-settings");
    app.wait_for("the tab", |state| state.page()["tab"] == "settings");
    let state = into_sight(&app, "system-detailed-log");
    assert!(
        state.visible("system-log-level").is_some(),
        "says who set the level"
    );
    app.click("system-detailed-log");
    click_saves(
        &app,
        "system-start-at-logon",
        ("/start_at_logon", &json!(true)),
    );
    assert_eq!(saved(app.home())["debug_log"], false, "a dimmed switch");
    assert!(!app.log().contains("detailed log"), "{}", app.log());
    app.close();
}

#[test]
fn test_the_logs_buttons_are_in_the_system_section() {
    let app = on_tab("settings");
    let state = into_sight(&app, "system-save-diagnostics");
    let system = state.whole("settings-system").expect("the section");
    for name in ["system-open-logs", "system-save-diagnostics"] {
        let button = state.whole(name).expect("the button");
        assert!(
            button.top >= system.top && button.top + button.height <= system.top + system.height,
            "{name}"
        );
    }
    app.click("system-open-logs");
    app.wait_for("the logs shown", |_| {
        asked_of(app.home(), "folder").contains(&json!({"opened": "logs"}))
    });
    app.close();
}

#[test]
fn test_the_start_at_logon_switch_is_saved() {
    let app = on_tab("settings");
    click_saves(
        &app,
        "system-start-at-logon",
        ("/start_at_logon", &json!(true)),
    );
    app.wait_for("the entry written", |_| {
        asked_of(app.home(), "start at logon").contains(&json!("write"))
    });
    click_saves(
        &app,
        "system-start-at-logon",
        ("/start_at_logon", &json!(false)),
    );
    app.wait_for("the entry deleted", |_| {
        asked_of(app.home(), "start at logon").contains(&json!("delete"))
    });
    app.close();
}

/// A theme's card recolours the whole window at once, the rail and the header too.
#[test]
fn test_a_theme_card_recolours_the_window() {
    let app = on_tab("settings");
    click_saves(
        &app,
        "theme-gruvbox_light",
        ("/theme", &json!("gruvbox_light")),
    );
    app.wait_for("the light theme", |state| {
        state.page()["theme"] == "gruvbox_light" && state.page()["appearance"] == "dark"
    });
    let light = app.picture().get_pixel(4, 4).0;
    click_saves(&app, "theme-dracula", ("/theme", &json!("dracula")));
    app.wait_for("Dracula", |state| state.page()["theme"] == "dracula");
    let dark = app.picture().get_pixel(4, 4).0;
    let brightness = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b);
    assert!(brightness(light) > 500, "a light rail: {light:?}");
    assert!(brightness(dark) < 250, "a dark rail: {dark:?}");
    app.close();
}

/// The language picked relabels the window and the tray's menu.
#[test]
fn test_the_language_menu_relabels_the_window_and_the_tray() {
    let app = on_tab("settings");
    into_sight(&app, "language");
    let relabelled = asked_of(app.home(), "tray").len();
    app.click("language");
    app.wait_for("the list", |state| state.visible("language-es").is_some());
    app.click("language-es");
    app.wait_for("Spanish saved", |_| saved(app.home())["language"] == "es");
    let state = app.wait_for("the rail relabelled", |state| {
        state.page()["title"] == "Ajustes"
    });
    assert_eq!(state.page()["language"], "es");
    let bundled = Translator::bundled();
    let quit = |code: &str| bundled.keys(code)["tray.quit"].clone();
    assert_ne!(quit("es"), quit("en"), "a word of its own in Spanish");
    app.wait_for("the tray relabelled", |_| {
        asked_of(app.home(), "tray").len() > relabelled
    });
    let tray = asked_of(app.home(), "tray");
    let labels = &tray[relabelled]["relabel"]; // the language's own, not a later save's
    assert_eq!(
        labels["quit"],
        quit("es"),
        "the tray menu in Spanish: {labels}"
    );
    app.close();
}
