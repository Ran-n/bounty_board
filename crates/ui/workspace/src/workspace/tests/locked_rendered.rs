/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:58:23.283766
+ Revised: 	2026/12/22 16:02:42.819800
*/

//! The licence screen with the notice of a new version and Settings above it, as drawn and clicked.

use super::pages::Found;
use bounty_board_ui_shared::harness::{App, Appearance, Show};

fn assert_every_look(app: &App, name: &str) {
    let looks = [
        ("dark", Appearance::Dark, 1180.0, "en"),
        ("light", Appearance::Light, 1180.0, "en"),
        ("narrow_dark", Appearance::Dark, 760.0, "en"),
        ("narrow_light", Appearance::Light, 760.0, "en"),
        ("narrow_spanish", Appearance::Dark, 760.0, "es"),
    ];
    for (look, appearance, width, language) in looks {
        app.show(Show {
            appearance: Some(appearance),
            width: Some(width),
            language: Some(language),
            ..Show::default()
        });
        app.assert_looks(env!("CARGO_MANIFEST_DIR"), &format!("{name}_{look}"));
    }
    app.show(Show {
        appearance: Some(Appearance::Dark),
        width: Some(1180.0),
        language: Some("en"),
        ..Show::default()
    });
}

/// A locked copy can still update itself and reach Settings: the notice and the Settings button stand above the
/// licence screen, and Settings has a way back to it.
#[test]
fn rendered_the_licence_screen_offers_the_new_version_and_settings() {
    let app = Found::LockedOut.open();
    let state = app.wait_for("the licence screen", |state| {
        state.visible("licence-card").is_some()
    });
    assert_eq!(state.page()["locked"], true);
    assert_eq!(state.page()["header"]["update"], "Install 1.2.0");
    assert!(state.visible("update-notice").is_some());
    assert!(state.visible("locked-settings").is_some());
    assert_every_look(&app, "locked_update");
    app.click("locked-settings");
    let state = app.wait_for("Settings", |state| {
        state.page()["locked_page"] == "Settings"
    });
    assert!(state.visible("licence-card").is_none());
    assert!(
        state.visible("update-notice").is_some(),
        "still offered over Settings"
    );
    assert_every_look(&app, "locked_settings");
    app.click("locked-back");
    app.wait_for("the licence screen", |state| {
        state.visible("licence-card").is_some() && state.page()["locked_page"] == "Licence"
    });
    app.click("update-notice");
    app.wait_for("Settings at its updates", |state| {
        state.page()["locked_page"] == "Settings"
    });
    app.close();
}
