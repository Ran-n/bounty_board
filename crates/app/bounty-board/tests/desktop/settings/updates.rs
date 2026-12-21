/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 23:23:57.560085
+ Revised: 	2026/12/20 23:23:57.560085
*/

//! A new version, as the header offers it and as the Settings tab's Updates section says it: the same buttons, whichever
//! is clicked.

use crate::app;
use bounty_board::demo::{TWISTS_ENV, outside::asked, pc::FINISH_DOWNLOAD};
use bounty_board_ui_shared::harness::{App, State};
use serde_json::{Value, json};

fn offered(state: &State) -> &Value {
    &state.page()["header"]["update"]
}

/// The Updates section's main button, as `[label, action]`.
fn primary(state: &State) -> &Value {
    &state.page()["shown"]["updates"]["primary"]
}

#[test]
fn test_the_header_offers_a_new_version_and_installs_it_as_settings_does() {
    let app = App::drawn(app().environment(TWISTS_ENV, "new-version"));
    app.click("tab-settings");
    let state = app.wait_for("the offer", |state| {
        offered(state).is_string() && state.page()["tab"] == "settings"
    });
    assert_eq!(offered(&state), "Install 99.0.0");
    assert_eq!(primary(&state), &json!(["Install 99.0.0", "Install"]));
    app.click("update-notice");
    let state = app.wait_for("the download", |state| {
        offered(state) == "Downloading… 50%" && primary(state)[1] == "Wait"
    });
    assert_eq!(primary(&state)[0], "Downloading 99.0.0… 50%");
    let downloads = asked(app.home()).into_iter();
    let downloads: Vec<Value> = downloads
        .filter(|(port, _)| port == "update download")
        .map(|(_, what)| what)
        .collect();
    assert_eq!(downloads, [json!("99.0.0")], "the header's click installs");
    std::fs::write(app.home().join(FINISH_DOWNLOAD), "").expect("the download let go on");
    let state = app.wait_for("downloaded and checked", |state| {
        offered(state) == "Restart to update"
    });
    let restart = json!(["Restart to update", "Restart"]);
    assert_eq!(primary(&state), &restart, "the same in Settings");
    let install = &state.page()["shown"]["updates"]["install"];
    assert_eq!(
        install[0],
        "Version 99.0.0 is downloaded and checked. Restart Bounty Board to finish installing it."
    );
    app.close();
}
