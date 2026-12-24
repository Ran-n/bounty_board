/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:29.872507
+ Revised: 	2026/12/24 03:27:25.870397
*/

//! A new version, from the header to the restart, on demo worlds where one is out (`Twist::NewVersion`): the notice
//! and what a click on it does, skipping it in Settings, a build that can't be installed (run from source, unsigned,
//! damaged) and the restart that installs it. The ported cases of `tests/ui/test_updates_view.py` that need the whole
//! window, of `tests/desktop/test_updates.py`, `test_update_install.py` and `test_update_unsigned.py`.

mod installing;
mod stopped_setup;

use crate::{app, assert_every_look, into_sight, saved};
use bounty_board::demo::{TWISTS_ENV, outside::asked, web::OUT_LATER};
use bounty_board_ui_shared::harness::{App, State};
use serde_json::Value;

const OUT: &str = "Version 99.0.0 is out";
/// What the header offers for a version this copy can install.
const INSTALL: &str = "Install 99.0.0";
/// A new version, out and installable from the app.
const INSTALLABLE: &str = "new-version";
/// A new version, out, while the app runs from source: it offers nothing (docs/design-decisions.md, "A build from
/// source offers nothing about new versions").
const FROM_SOURCE: &str = "new-version,from-source";

/// What the header offers.
fn offered(state: &State) -> &Value {
    &state.page()["header"]["update"]
}

/// The app on the world `twists` make, drawn.
fn on(twists: &str) -> App {
    App::drawn(app().environment(TWISTS_ENV, twists))
}

/// Closed and started again on the same folder and world.
fn again_on(app: App, twists: &str) -> App {
    let home = app.close_and_keep();
    let app = App::start_in(home, self::app().environment(TWISTS_ENV, twists));
    app.wait_for("the window", |state| state.frame() > 0);
    app
}

/// The Settings tab's Updates section, as it says itself.
fn section(state: &State) -> &Value {
    &state.page()["shown"]["updates"]
}

/// Settings opened, its Updates section in sight.
fn at_updates(app: &App) {
    app.click("tab-settings");
    app.wait_for("Settings", |state| state.page()["tab"] == "settings");
    into_sight(app, ("settings", "settings-updates"));
}

/// How often the app asked for a download.
fn downloads(app: &App) -> usize {
    let asked = asked(app.home()).into_iter();
    asked.filter(|(port, _)| port == "update download").count()
}

#[test]
fn test_the_header_shows_nothing_until_a_version_is_out() {
    let app = App::drawn(app());
    assert!(offered(&app.state()).is_null());
    app.click("check-now");
    app.wait_for("the check to end", |state| {
        state.page()["header"]["at_work"] == false && offered(state).is_null()
    });
    assert!(!app.log().contains("is out"), "{}", app.log());
    app.close();
}

#[test]
fn test_the_header_shows_the_new_version_in_the_accent_colour() {
    let app = on(INSTALLABLE);
    assert_eq!(offered(&app.state()), INSTALL);
    assert_every_look(&app, "updates/install");
    app.close();
}

#[test]
fn test_the_header_says_the_new_version_is_out() {
    let app = on(INSTALLABLE);
    assert_eq!(offered(&app.state()), INSTALL);
    app.wait_for_log("version 99.0.0 is out");
    app.close();
}

#[test]
fn test_the_header_with_the_notice_looks_as_reviewed_in_the_dark_theme() {
    let app = on(INSTALLABLE);
    app.hover_at((1174.0, 6.0));
    app.assert_looks(env!("CARGO_MANIFEST_DIR"), "updates/notice_dark");
    app.close();
}

/// The light theme picked on its card in Settings, then the Tournaments tab's header.
#[test]
fn test_the_header_with_the_notice_looks_as_reviewed_in_the_light_theme() {
    let app = on(INSTALLABLE);
    app.click("tab-settings");
    app.wait_for("Settings", |state| state.page()["tab"] == "settings");
    into_sight(&app, ("settings", "theme-gruvbox_light"));
    app.click("theme-gruvbox_light");
    app.wait_for("the light theme saved", |_| {
        saved(app.home())["theme"] == "gruvbox_light"
    });
    app.click("tab-regionals");
    app.wait_for("the Tournaments tab in the light theme", |state| {
        state.page()["theme"] == "gruvbox_light" && state.page()["tab"] == "regionals"
    });
    app.hover_at((1174.0, 6.0));
    app.assert_looks(env!("CARGO_MANIFEST_DIR"), "updates/notice_gruvbox_light");
    app.close();
}

#[test]
fn test_an_unsigned_new_version_leaves_the_header_empty() {
    let app = on("new-version,unsigned");
    app.wait_for_log("release 99.0.0 has no signed build yet");
    assert!(offered(&app.state()).is_null());
    app.close();
}

#[test]
fn test_an_unsigned_version_is_never_offered() {
    let app = on("new-version,unsigned");
    app.wait_for_log("release 99.0.0 has no signed build yet");
    assert!(offered(&app.state()).is_null());
    at_updates(&app);
    let state = app.state();
    assert!(section(&state)["primary"].is_null(), "{}", section(&state));
    let app = again_on(app, "new-version,unsigned");
    assert!(offered(&app.state()).is_null(), "offered after a restart");
    assert_eq!(app.errors(), "");
    app.close();
}

/// The notice only tells of the version once an install failed (installing::failed): a click opens Settings.
#[test]
fn test_clicking_the_notice_opens_settings_scrolled_to_updates() {
    let app = installing::failed();
    app.click("update-notice");
    let state = app.wait_for("Settings at Updates", |state| {
        state.page()["tab"] == "settings" && state.whole("updates-result").is_some()
    });
    assert_eq!(section(&state)["result"][0], OUT);
    app.wait_for("the tab saved", |_| {
        saved(app.home())["view"]["tab"] == "settings"
    });
    app.close();
}

#[test]
fn test_clicking_the_notice_opens_settings_at_updates() {
    let app = installing::failed();
    app.click("tab-regionals");
    app.wait_for("Tournaments", |state| state.page()["tab"] == "regionals");
    app.click("update-notice");
    let state = app.wait_for("the Updates section in sight", |state| {
        state.page()["tab"] == "settings" && state.visible("settings-updates").is_some()
    });
    assert_eq!(
        section(&state)["result"][1],
        "News",
        "said in the accent colour"
    );
    app.wait_for("the tab saved", |_| {
        saved(app.home())["view"]["tab"] == "settings"
    });
    app.close();
}

/// Skip this version, in Settings.
fn skip(app: &App) {
    at_updates(app);
    into_sight(app, ("settings", "updates-skip"));
    app.click("updates-skip");
    app.wait_for("the version saved as skipped", |_| {
        saved(app.home())["updates"]["skipped"] == "99.0.0"
    });
}

#[test]
fn test_a_skipped_version_leaves_the_header() {
    let app = on(INSTALLABLE);
    skip(&app);
    app.wait_for("the notice gone", |state| offered(state).is_null());
    app.close();
}

#[test]
fn test_skipping_in_settings_hides_the_header_notice_at_once() {
    let app = on(INSTALLABLE);
    skip(&app);
    let state = app.wait_for("the notice gone", |state| offered(state).is_null());
    assert_eq!(
        section(&state)["result"][0],
        "Version 99.0.0 is out (skipped)"
    );
    app.close();
}

#[test]
fn test_skip_hides_the_notice_and_it_stays_hidden_after_a_restart() {
    let app = on(INSTALLABLE);
    skip(&app);
    app.wait_for("the notice gone", |state| offered(state).is_null());
    let app = again_on(app, INSTALLABLE);
    assert_eq!(saved(app.home())["updates"]["skipped"], "99.0.0");
    assert!(
        offered(&app.state()).is_null(),
        "the skipped version came back"
    );
    app.close();
}

#[test]
fn test_dont_skip_brings_it_back() {
    let app = on(INSTALLABLE);
    skip(&app);
    into_sight(&app, ("settings", "updates-unskip"));
    app.click("updates-unskip");
    app.wait_for("the skip cleared", |_| {
        saved(app.home())["updates"]["skipped"] == ""
    });
    app.wait_for("the notice back", |state| offered(state) == INSTALL);
    app.close();
}

/// Settings stays open while a background check finds the version: its Updates section says so without being opened
/// again.
#[test]
fn test_a_background_check_redraws_the_open_updates_section() {
    let app = on("new-version,version-later");
    at_updates(&app);
    let state = app.state();
    // Python's world had never looked ("Not checked yet"); the demo's first check, two hours before the window opened,
    // looked for a new version too and found none.
    assert_eq!(
        section(&state)["result"][0],
        "Bounty Board 1.0.0 is up to date (checked 2 h ago)"
    );
    std::fs::write(app.home().join(OUT_LATER), "").expect("the version out");
    // Both waited for: the window says its header first, so a check that ends in between is only in the section.
    let state = app.wait_for("the section and the header redrawn", |state| {
        section(state)["result"][0] == OUT && offered(state) == INSTALL
    });
    assert_eq!(state.page()["tab"], "settings");
    app.close();
}

/// A build from source: no notice, no check of the forges, and Settings says how such a copy is updated.
#[test]
fn test_from_source_the_header_offers_nothing_and_settings_says_how_to_update() {
    let app = on(FROM_SOURCE);
    assert!(offered(&app.state()).is_null(), "{}", offered(&app.state()));
    at_updates(&app);
    let state = app.state();
    assert_eq!(section(&state)["from_source"], true, "{}", section(&state));
    assert_eq!(
        section(&state)["result"][0],
        "This copy was built from source. Update it with git pull and a new build."
    );
    assert!(section(&state)["primary"].is_null(), "{}", section(&state));
    assert!(
        !app.log().contains("is out"),
        "nothing asked the forges: {}",
        app.log()
    );
    assert_eq!(downloads(&app), 0, "nothing to install it with");
    app.close();
}
