/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:30.206605
+ Revised: 	2026/12/21 12:37:02.404062
*/

//! What a restart finds as it was left: the open tab, every tab's filters, the Detailed log switch; and what a start
//! says of itself: the first after an update, and one on a database with nothing in it yet.

use super::searched;
use crate::{again, app, data::counts, saved, tray::assert_quit_cleanly};
use bounty_board::demo::{TWISTS_ENV, saves::REFUSE_SAVES};
use bounty_board_licence::testing::KEY;
use bounty_board_ui_shared::harness::{App, Key};

/// Open `tab` with a click on the rail.
fn go(app: &App, tab: &str) {
    app.click(&format!("tab-{tab}"));
    app.wait_for(tab, |state| state.page()["tab"] == tab);
}

/// Click `name`, and wait until `place` in the settings file says `expected`.
fn click_saves(app: &App, name: &str, (place, expected): (&str, serde_json::Value)) {
    app.click(name);
    app.wait_for(name, |_| {
        saved(app.home()).pointer(place) == Some(&expected)
    });
}

#[test]
fn test_the_open_tab_and_every_tabs_filters_survive_a_restart() {
    let app = App::drawn(app());
    searched(&app, "porto");
    go(&app, "stores");
    click_saves(&app, "stores-past", ("/view/stores/show_past", true.into()));
    go(&app, "products");
    click_saves(
        &app,
        "products-upcoming",
        ("/view/products/upcoming_only", true.into()),
    );
    go(&app, "events");
    let app = again(app);
    let view = &saved(app.home())["view"];
    assert_eq!(view["tab"], "events");
    assert_eq!(view["regionals"]["query"], "porto");
    assert_eq!(view["stores"]["show_past"], true);
    assert_eq!(view["products"]["upcoming_only"], true);
    let state = app.wait_for("the window on the events tab", |state| {
        state.page()["tab"] == "events"
    });
    assert_eq!(state.page()["title"], "All events");
    go(&app, "regionals");
    let state = app.wait_for("the search applied", |state| {
        state.page()["shown"]["count"]
            .as_str()
            .is_some_and(|count| count.starts_with("1 of"))
    });
    assert_eq!(state.page()["shown"]["filters"]["query"], "porto");
    app.close();
}

/// `text` typed in the open tab's search `name`, not sent with Enter; `filters` is where the tab tells of it.
fn typed(app: &App, (name, filters): (&str, &str), text: &str) {
    let told = |state: &bounty_board_ui_shared::harness::State, what: &str| {
        state.page().pointer(&format!("{filters}/{what}")).cloned()
    };
    app.click(name);
    app.wait_for("the keyboard in the search box", |state| {
        told(state, "searching") == Some(true.into())
    });
    app.type_text(text);
    app.wait_for("the search typed", |state| {
        told(state, "query") == Some(text.into())
    });
}

/// Saves refused, the All events and Stores searches typed in and left for Map: neither could save itself.
fn typed_while_saves_are_refused(app: &App) {
    std::fs::write(app.home().join(REFUSE_SAVES), "refused").expect("saves refused from now on");
    go(app, "events");
    typed(
        app,
        ("events-search", "/shown"),
        "typed, never left the field",
    );
    go(app, "stores");
    typed(app, ("stores-search", "/shown/filters"), "dragon");
    go(app, "map");
    let view = &saved(app.home())["view"];
    let queries = (&view["events"]["query"], &view["stores"]["query"]);
    assert_eq!(queries, (&"".into(), &"".into()), "{view}");
}

/// A start on a saved tab shows its title and marks it on the rail, and going to a tab saves it. Every tab's filters
/// are saved with the window, the hidden ones too: what is typed in the All events and Stores searches can't save
/// itself as it is left (saves refused then, `Twist::RefusedSaves`), and the shell's own save as the window closes
/// writes it, both tabs out of sight by then.
#[test]
fn test_shell_restores_the_last_tab_and_saves_every_filter() {
    let app = App::drawn(app().environment(TWISTS_ENV, "refused-saves"));
    go(&app, "events");
    app.wait_for("All events saved as open", |_| {
        saved(app.home())["view"]["tab"] == "events"
    });
    let app = App::start_in(
        app.close_and_keep(),
        crate::app().environment(TWISTS_ENV, "refused-saves"),
    );
    let state = app.wait_for("the window on All events", |state| {
        state.frame() > 0 && state.page()["tab"] == "events"
    });
    assert_eq!(state.page()["title"], "All events");
    assert_eq!(state.selected(), ["tab-events"], "marked on the rail");
    go(&app, "map");
    app.wait_for("Map saved as open", |_| {
        saved(app.home())["view"]["tab"] == "map"
    });
    typed_while_saves_are_refused(&app);
    std::fs::remove_file(app.home().join(REFUSE_SAVES)).expect("saves let through again");
    let app = again(app);
    let view = &saved(app.home())["view"];
    assert_eq!(view["events"]["query"], "typed, never left the field");
    assert_eq!(view["stores"]["query"], "dragon");
    assert_eq!(view["tab"], "map");
    let state = app.wait_for("the window on Map", |state| state.page()["tab"] == "map");
    assert_eq!(state.selected(), ["tab-map"]);
    app.close();
}

#[test]
fn test_the_detailed_log_switch_survives_a_restart() {
    let app = App::drawn(app());
    go(&app, "settings");
    crate::into_sight(&app, ("settings", "system-detailed-log"));
    click_saves(&app, "system-detailed-log", ("/debug_log", true.into()));
    app.wait_for_log("detailed log on");
    let before = app.log().matches("detailed log on").count();
    let app = again(app);
    assert_eq!(saved(app.home())["debug_log"], true);
    app.wait_for("detail switched on again at start", |_| {
        app.log().matches("detailed log on").count() > before
    });
    app.close();
}

#[test]
fn test_closing_the_window_quits_cleanly() {
    let mut app = App::drawn(app());
    app.post_close();
    assert_quit_cleanly(&mut app);
}

#[test]
fn test_the_first_start_after_an_update_says_updated_to() {
    let launch = app().environment("BOUNTY_BOARD_UPDATED_FROM", "0.9.0");
    let app = App::drawn(launch);
    app.wait_for("told", |state| {
        state
            .messages()
            .iter()
            .any(|(_, text)| *text == "Updated to 1.0.0")
    });
    app.close();
}

/// The first start after an update says so as the window opens, licensed or not: on the licence screen too, and what
/// the earlier version left is deleted. Activating the app afterwards doesn't say it again.
#[test]
fn regression_the_first_start_after_an_update_says_so_on_the_licence_screen_too() {
    let unlicensed = || app().environment(TWISTS_ENV, "unlicensed");
    let home = App::drawn(unlicensed()).close_and_keep();
    let spent = home.path().join("updates").join("0.9.0");
    std::fs::create_dir_all(spent.join("app")).expect("what the update to 1.0.0 left");
    let app = App::start_in(
        home,
        unlicensed().environment("BOUNTY_BOARD_UPDATED_FROM", "0.9.0"),
    );
    let state = app.wait_for("told on the licence screen", |state| {
        state
            .messages()
            .iter()
            .any(|(_, text)| *text == "Updated to 1.0.0")
    });
    assert_eq!(state.page()["locked"], true);
    app.wait_for_log("left by an earlier update");
    assert!(!spent.exists(), "deleted");
    activate(&app);
    assert_eq!(
        app.log().matches("updated from 0.9.0 to 1.0.0").count(),
        1,
        "said once"
    );
    assert_eq!(app.errors(), "");
    app.close();
}

/// A start after an update that failed says why as the window opens, on the licence screen too.
#[test]
fn regression_a_failed_update_is_told_on_the_licence_screen_too() {
    let unlicensed = || app().environment(TWISTS_ENV, "unlicensed");
    let home = App::drawn(unlicensed()).close_and_keep();
    let updates = home.path().join("updates");
    std::fs::create_dir_all(&updates).expect("the updates folder");
    let result = serde_json::json!({"version": "99.0.0", "problem": "copy", "detail": ""});
    std::fs::write(updates.join("result.json"), result.to_string()).expect("the helper's word");
    let app = App::start_in(home, unlicensed());
    let state = app.wait_for("told on the licence screen", |state| {
        state
            .messages()
            .iter()
            .any(|(problem, text)| *problem && text.contains("99.0.0"))
    });
    assert_eq!(state.page()["locked"], true);
    assert!(!updates.join("result.json").exists(), "told once");
    assert!(
        app.errors().contains("the last update, to 99.0.0, failed"),
        "{}",
        app.errors()
    );
    app.close();
}

/// The key typed on the licence screen and sent with Enter, and the tabs open.
fn activate(app: &App) {
    app.wait_for("the key field in use", |state| {
        state.page()["lock"]["focused"] == true
    });
    app.shortcut("end");
    app.type_text(KEY);
    app.wait_for("the key typed", |state| state.page()["lock"]["key"] == KEY);
    app.press(Key::Enter);
    app.wait_for("the tabs", |state| state.page()["locked"] == false);
}

/// What each tab says when there is nothing to show, by its words.
const NOTHING: [(&str, &str); 5] = [
    (
        "regionals",
        "No tournaments yet. The first check runs right after start-up.",
    ),
    (
        "stores",
        "No store events within 150 km yet. They are looked up with every check.",
    ),
    ("events", "No events yet."),
    (
        "products",
        "No products yet. Click Check products to read the list now; every check reads it too.",
    ),
    (
        "players",
        "No players yet. Add yourself and anyone you register for.",
    ),
];

/// A first start on nothing (`Twist::Empty`): the site and the shops list nothing, and no player was added. Every tab
/// is made on the empty database and says so; the Map and Settings tabs draw too.
#[test]
fn test_every_view_builds_on_an_empty_database() {
    let app = App::drawn(app().environment(TWISTS_ENV, "empty"));
    let state = app.wait_for("the tabs", |state| state.page()["locked"] == false);
    assert_eq!(state.page()["tabs"].as_array().map(Vec::len), Some(8));
    let empty = |home| {
        let held = counts(home);
        (held.tournaments, held.store_events, held.products)
    };
    assert_eq!(empty(app.home()), (0, 0, 0));
    let mut said = Vec::new();
    for (tab, _) in NOTHING {
        go(&app, tab);
        let state = app.wait_for("drawn", |state| !state.page()["shown"]["nothing"].is_null());
        said.push((tab, state.page()["shown"]["nothing"].clone()));
    }
    let expected: Vec<_> = NOTHING
        .iter()
        .map(|(tab, words)| (*tab, serde_json::Value::from(*words)))
        .collect();
    assert_eq!(said, expected);
    // The first check's summary is the one alert: it found nothing.
    go(&app, "alerts");
    let state = app.wait_for("drawn", |state| state.page()["shown"]["loaded"] == true);
    let entries = state.page()["shown"]["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let titles: Vec<_> = entries.iter().map(|entry| entry["title"].clone()).collect();
    assert_eq!(titles, ["Watching 0 events, 0 upcoming tournaments"]);
    for tab in ["map", "settings"] {
        go(&app, tab);
        app.wait_for("drawn", |state| state.page()["shown"].is_object());
    }
    assert_eq!(empty(app.home()), (0, 0, 0), "still nothing");
    assert_eq!(app.errors(), "");
    app.close();
}
