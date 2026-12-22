/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:12.163988
+ Revised: 	2026/12/22 18:31:54.900023
*/

//! The Updates section in each of its states (`test_updates_view.py`).

use super::{UPDATES, assert_every_look, bring, is_at_top};
use crate::tests::pages::Found;
use serde_json::{Value, json};

/// The section as it is in `found`, in every look.
fn assert_looks(found: Found, name: &str, primary: &Value) {
    let app = found.open();
    let state = bring(&app, UPDATES);
    assert_eq!(&state.page()["updates"]["primary"], primary);
    assert_every_look(&app, name, Some(UPDATES));
    app.close();
}

#[test]
fn rendered_a_new_version_that_can_be_installed() {
    let primary = json!(["Install 99.0.0", "Install"]);
    assert_looks(Found::Out, "update_out", &primary);
}

#[test]
fn rendered_a_new_version_without_a_build() {
    assert_looks(Found::NoBuild, "update_no_build", &Value::Null);
}

#[test]
fn rendered_a_skipped_version() {
    assert_looks(Found::Skipped, "update_skipped", &Value::Null);
}

#[test]
fn rendered_while_a_new_version_is_looked_for_check_now_is_dimmed() {
    let app = Found::Checking.open();
    bring(&app, UPDATES);
    app.click("updates-check");
    let state = app.wait_for("the check", |state| {
        state.page()["updates"]["checking"] == true
    });
    let said = json!(["Checking for a new version…", "Quiet"]);
    assert_eq!(state.page()["updates"]["result"], said);
    assert_every_look(&app, "update_checking", Some(UPDATES));
    app.close();
}

#[test]
fn rendered_a_new_version_being_prepared() {
    let primary = json!(["Preparing 99.0.0…", "Wait"]);
    assert_looks(Found::Preparing, "update_preparing", &primary);
}

/// Cancel stands beside the progress, on its row.
#[test]
fn rendered_a_new_version_on_its_way() {
    let app = Found::Downloading.open();
    let state = bring(&app, UPDATES);
    let primary = json!(["Downloading 99.0.0… 40%", "Wait"]);
    assert_eq!(state.page()["updates"]["primary"], primary);
    assert_eq!(state.page()["updates"]["cancel"], true);
    let progress = state.visible("updates-primary").expect("the progress");
    let cancel = state.visible("updates-cancel").expect("Cancel");
    assert!(
        cancel.left >= progress.left + progress.width,
        "{cancel:?} beside {progress:?}"
    );
    assert!(
        (cancel.top - progress.top).abs() < 1.0,
        "{cancel:?} level with {progress:?}"
    );
    assert_every_look(&app, "update_downloading", Some(UPDATES));
    app.close();
}

#[test]
fn rendered_a_new_version_ready_to_start() {
    let primary = json!(["Restart to update", "Restart"]);
    assert_looks(Found::Ready, "update_ready", &primary);
}

#[test]
fn rendered_a_new_version_that_could_not_be_installed() {
    let primary = json!(["Install 99.0.0", "Install"]);
    assert_looks(Found::Failed, "update_failed", &primary);
}

/// As when the header's notice is clicked.
#[test]
fn rendered_scroll_to_updates_targets_the_section_key() {
    let app = Found::Out.open();
    app.resize(760.0, 520.0);
    assert!(app.state().visible(UPDATES.0).is_none());
    app.shortcut("ctrl-u");
    let state = app.wait_for("the updates", |state| is_at_top(state, UPDATES));
    assert!(state.visible("updates-primary").is_some());
    app.close();
}

#[test]
fn rendered_release_notes_open_the_release_page_in_the_chosen_browser() {
    let app = Found::Out.open();
    bring(&app, UPDATES);
    app.click("updates-notes");
    let state = app.wait_for("the page", |state| !state.links().is_empty());
    let page = bounty_board_update::testing::release("99.0.0").page_url;
    assert_eq!(state.links(), [page]);
    app.close();
}

#[test]
fn rendered_a_version_is_skipped_and_offered_again() {
    let app = Found::Out.open();
    bring(&app, UPDATES);
    app.click("updates-skip");
    app.wait_for("it skipped", |state| {
        state.visible("updates-unskip").is_some()
    });
    app.click("updates-unskip");
    let state = app.wait_for("it offered", |state| {
        state.visible("updates-skip").is_some()
    });
    assert_eq!(state.page()["saved"]["updates"]["skipped"], "");
    app.close();
}

/// From Install to the restart, which quits the app once the new version was started.
#[test]
fn rendered_a_new_version_is_installed_and_restarted_into() {
    let app = Found::Out.open();
    bring(&app, UPDATES);
    app.click("updates-primary");
    let ready = json!(["Restart to update", "Restart"]);
    app.wait_for("it ready", |state| {
        state.page()["updates"]["primary"] == ready
    });
    bring(&app, UPDATES);
    app.click("updates-primary");
    let order = json!(["helper", "quit"]);
    app.wait_for("the restart", |state| state.page()["order"] == order);
    app.close();
}

/// A build from source names its version and how it is updated, and offers nothing else.
#[test]
fn rendered_a_build_from_source_shows_no_update_controls() {
    let app = Found::FromSource.open();
    let state = bring(&app, UPDATES);
    assert_eq!(state.page()["updates"]["from_source"], true);
    assert!(state.visible("updates-from-source").is_some());
    for control in [
        "updates-switch",
        "updates-check",
        "updates-notes",
        "updates-skip",
        "updates-primary",
        "updates-cancel",
    ] {
        assert!(state.whole(control).is_none(), "{control} shown");
    }
    assert_every_look(&app, "update_from_source", Some(UPDATES));
    app.close();
}
