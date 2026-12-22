/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:09.447437
+ Revised: 	2026/12/22 16:02:36.754159
*/

//! The licence, the looks, the app on this PC, and what is said when nothing holds (`test_views.py`,
//! `test_licence_view.py`).

use super::{
    APPEARANCE, CHANNELS, HEIGHT, HOME, LICENCE, LOOKS, SYSTEM, UPDATES, assert_every_look, bring,
};
use crate::tests::pages::Found;
use bounty_board_ui_shared::harness::{App, Appearance, Key, scratch};
use serde_json::json;

#[test]
fn rendered_how_the_app_looks_and_runs() {
    let app = Found::Used.open();
    assert_every_look(&app, "appearance", Some(LICENCE));
    assert_every_look(&app, "system", Some(SYSTEM));
    app.close();
}

/// No new version, and a test licence that must be confirmed online soon.
#[test]
fn rendered_a_test_licence_whose_days_offline_run_out() {
    let app = Found::Offline.open();
    let state = app.state();
    let page = state.page();
    let said = |at: usize| page["licence"][at].as_str().unwrap_or_default();
    assert!(
        said(0).starts_with("Test licence · ends on "),
        "{}",
        said(0)
    );
    assert!(said(1).starts_with("Connect to the internet before"));
    let result = page["updates"]["result"][0].as_str().unwrap_or_default();
    assert!(result.contains("0.16.1 is up to date"), "{result}");
    assert_every_look(&app, "offline_licence", Some(LICENCE));
    assert_every_look(&app, "update_none", Some(UPDATES));
    app.close();
}

/// The settings were reset, the licence is to be confirmed, the credential store is locked, the browser is gone, the
/// log level is set outside, and the check for a new version failed: each is said where it is.
#[test]
fn rendered_what_does_not_hold_is_said_where_it_is() {
    let app = Found::Wrong.open();
    let state = app.state();
    let page = state.page();
    let warning = page["warning"].as_str().unwrap_or_default();
    assert!(warning.contains("settings.json.bad"), "{warning}");
    let said = page["channels"]["secrets"][0]["help"].as_str();
    let unreadable = "Windows Credential Manager can't be read right now.";
    assert!(said.is_some_and(|said| said.starts_with(unreadable)));
    assert_eq!(page["system"]["browser_missing"], true);
    assert!(state.whole("system-browser-missing").is_some());
    assert_eq!(page["updates"]["result"][1], "Wrong");
    assert_every_look(&app, "wrong_home", Some(HOME));
    assert_every_look(&app, "wrong_channels", Some(CHANNELS));
    assert_every_look(&app, "wrong_system", Some(SYSTEM));
    app.close();
}

/// Click the tray's switch and wait for it: what was clicked before it has been heard by then.
fn switch_the_tray(app: &App) -> bounty_board_ui_shared::harness::State {
    app.click("system-close-to-tray");
    app.wait_for("the switch", |state| {
        state.page()["saved"]["close_to_tray"] == true
    })
}

#[test]
fn rendered_debug_log_switch_disabled_under_log_level_env() {
    let app = Found::Wrong.open();
    let state = bring(&app, SYSTEM);
    assert!(state.visible("system-log-level").is_some());
    app.click("system-detailed-log");
    let state = switch_the_tray(&app);
    assert_eq!(state.page()["saved"]["debug_log"], false);
    app.close();
}

/// The setting alone: that the click changes the log too is seen in the whole app (`test_the_detailed_log_switch_is_saved`,
/// batch U8).
#[test]
fn rendered_the_detailed_log_setting_goes_on_and_off() {
    let app = Found::New.open();
    let state = bring(&app, SYSTEM);
    assert!(state.whole("system-log-level").is_none());
    for on in [true, false] {
        app.click("system-detailed-log");
        app.wait_for("the switch", |state| {
            state.page()["saved"]["debug_log"] == on
        });
    }
    app.close();
}

#[test]
fn rendered_the_logs_buttons_are_in_the_system_section() {
    let app = Found::New.open();
    let state = bring(&app, SYSTEM);
    let section = state.visible(SYSTEM.0).expect("the section");
    for name in ["system-open-logs", "system-save-diagnostics"] {
        let button = state.visible(name).expect("in sight");
        assert_eq!(state.whole(name), Some(button), "{name} is whole");
        assert!(button.top > section.top);
        assert!(button.top + button.height < section.top + section.height);
    }
    app.close();
}

#[test]
fn rendered_the_folders_open() {
    let app = Found::New.open();
    bring(&app, SYSTEM);
    app.click("system-open-data");
    let data = r"C:\Bounty Board\data";
    app.wait_for("the data folder", |state| {
        state.page()["opened"] == json!([data])
    });
    app.click("system-open-logs");
    let both = json!([data, format!(r"{data}\logs")]);
    app.wait_for("the logs", |state| state.page()["opened"] == both);
    app.close();
}

/// The suggested name's `.zip` is kept, whatever was typed over it.
#[test]
fn rendered_save_diagnostics_success_message() {
    let app = Found::New.open();
    let folder = scratch();
    bring(&app, SYSTEM);
    app.will_save_to(&folder.path().join("diag"));
    app.click("system-save-diagnostics");
    let state = app.wait_for("the message", |state| !state.messages().is_empty());
    let offered = state.offered();
    let [offered] = offered[..] else {
        panic!("one dialog: {offered:?}")
    };
    assert!(
        offered.starts_with("bounty_board-diagnostics-"),
        "{offered}"
    );
    assert_eq!(offered.rsplit_once('.').map(|(_, kind)| kind), Some("zip"));
    let zip = folder.path().join("diag.zip");
    assert!(zip.exists());
    let said = format!("Diagnostics saved to {}", zip.display());
    assert_eq!(state.messages(), [(false, said.as_str())]);
    app.close();
}

#[test]
fn rendered_cancelled_dialog_does_nothing() {
    let app = Found::New.open();
    bring(&app, SYSTEM);
    app.click("system-save-diagnostics");
    app.wait_for("the dialog", |state| state.offered().len() == 1);
    let state = switch_the_tray(&app);
    assert!(state.messages().is_empty());
    assert_eq!(state.page()["system"]["saving_diagnostics"], false);
    app.close();
}

#[test]
fn rendered_a_language_is_picked_from_its_list() {
    let app = Found::New.open();
    for (look, appearance, width, language) in LOOKS {
        app.resize(width, HEIGHT);
        app.look("gruvbox", appearance, language);
        bring(&app, APPEARANCE);
        app.click("language");
        app.wait_for("the list", |state| state.visible("language-ja").is_some());
        app.hover_at((f64::from(width) - 6.0, 6.0));
        let name = format!("settings_languages_{look}");
        app.assert_looks(env!("CARGO_MANIFEST_DIR"), &name);
        app.press(Key::Escape);
        app.wait_for("no list", |state| state.visible("language-ja").is_none());
    }
    app.look("gruvbox", Appearance::Dark, "en");
    app.click("language");
    app.wait_for("the list", |state| state.visible("language-de").is_some());
    app.click("language-de");
    app.wait_for("German", |state| state.page()["saved"]["language"] == "de");
    app.close();
}

#[test]
fn rendered_a_theme_is_picked_by_its_card() {
    let app = Found::New.open();
    bring(&app, APPEARANCE);
    app.click("theme-nord");
    app.wait_for("the theme", |state| {
        state.page()["saved"]["theme"] == "nord"
    });
    app.close();
}

#[test]
fn rendered_the_settings_licence_has_an_icon() {
    let app = Found::New.open();
    let state = bring(&app, LICENCE);
    let standing = state.visible("licence-standing").expect("where it stands");
    let icon = state.visible("licence-icon").expect("its icon");
    assert!(icon.left >= standing.left && icon.top >= standing.top);
    assert!(icon.left + icon.width < standing.left + standing.width / 4.0);
    app.close();
}

/// Check now asks the licence server from the section, and the window is asked to follow what it says.
#[test]
fn rendered_check_now_asks_the_licence_server_from_settings() {
    let app = Found::Offline.open();
    let state = bring(&app, LICENCE);
    assert!(state.visible("licence-check").is_some());
    app.click("licence-check");
    let state = app.wait_for("the answer", |state| {
        state.page()["asked"] == json!(["FollowLicence"])
    });
    assert_eq!(state.page()["licence_asking"], false);
    app.close();
}
