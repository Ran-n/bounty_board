/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:14.958417
+ Revised: 	2026/12/22 16:02:37.020995
*/

//! The screen as it is drawn, and as it answers posted clicks and keys.

use super::page::Found;
use bounty_board_licence::testing::KEY;
use bounty_board_ui_shared::harness::{App, Appearance, Key};

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;

/// Dark and light, at the usual width and the least one, and in the language with the longest words at the least.
fn assert_every_look(app: &App, state: &str) {
    let looks = [
        ("dark", Appearance::Dark, WIDE, "en"),
        ("light", Appearance::Light, WIDE, "en"),
        ("narrow_dark", Appearance::Dark, NARROW, "en"),
        ("narrow_light", Appearance::Light, NARROW, "en"),
        ("narrow_spanish", Appearance::Dark, NARROW, "es"),
    ];
    for (look, appearance, width, language) in looks {
        app.resize(width, 820.0);
        app.look("gruvbox", appearance, language);
        app.hover_at((f64::from(width) - 6.0, 6.0)); // off what was clicked
        app.assert_looks(
            env!("CARGO_MANIFEST_DIR"),
            &format!("licence_{state}_{look}"),
        );
    }
    app.look("gruvbox", Appearance::Dark, "en");
}

/// Type `key` in the field, which has the keyboard from the start.
fn type_key(app: &App, key: &str) {
    app.wait_for("the field in use", |state| state.page()["focused"] == true);
    app.type_text(key);
    app.wait_for("the key", |state| state.page()["key"] == key);
}

#[test]
fn rendered_a_new_computer_asks_for_the_key_and_a_good_one_unlocks() {
    let app = Found::New.open();
    let state = app.wait_for("the field in use", |state| state.page()["focused"] == true);
    let asked = "Bounty Board needs a licence key. Enter the key you received to start using it.";
    assert_eq!(state.page()["message"], asked);
    assert!(state.visible("licence-support").is_some());
    assert!(state.visible("check-licence").is_none());
    assert_every_look(&app, "new");
    type_key(&app, KEY);
    app.click("activate");
    app.wait_for("the licence", |state| state.page()["licensed"] == true);
    app.close();
}

#[test]
fn rendered_enter_activates_and_a_refusal_is_said_with_the_field_ready_again() {
    let app = Found::Elsewhere.open();
    type_key(&app, KEY);
    app.press(Key::Enter);
    let state = app.wait_for("the refusal", |state| state.page()["problem"] == true);
    let said = state.page()["message"].as_str().unwrap_or_default();
    assert!(
        said.starts_with("This key is already in use on another computer."),
        "{said}"
    );
    let state = app.wait_for("the field again", |state| state.page()["focused"] == true);
    assert_eq!(state.page()["key"], KEY);
    assert_every_look(&app, "refused");
    app.close();
}

#[test]
fn rendered_a_licence_to_confirm_is_confirmed_with_check_now() {
    let app = Found::ToConfirm.open();
    assert_every_look(&app, "to_confirm");
    app.click("check-licence");
    app.wait_for("the licence", |state| state.page()["licensed"] == true);
    app.close();
}

/// The reason is in the colour of a problem, with Check now still there to try again.
#[test]
fn rendered_a_licence_that_could_not_be_confirmed_says_why() {
    let app = Found::Offline.open();
    app.click("check-licence");
    let state = app.wait_for("why not", |state| state.page()["problem"] == true);
    let said = state.page()["message"].as_str().unwrap_or_default();
    assert!(
        said.starts_with("The licence couldn't be confirmed:"),
        "{said}"
    );
    assert!(state.visible("check-licence").is_some());
    assert_every_look(&app, "unconfirmed");
    app.close();
}

#[test]
fn rendered_while_the_server_is_asked_everything_is_dimmed() {
    let app = Found::Asked.open();
    app.click("check-licence");
    let state = app.wait_for("the question", |state| state.page()["asking"] == true);
    assert!(state.visible("licence-at-work").is_some());
    app.click("licence-key");
    app.type_text("x");
    app.click("activate");
    assert_eq!(app.state().page()["key"], "", "it takes nothing now");
    assert_every_look(&app, "asking");
    app.close();
}

/// The window can't be lower than this: the whole card is still in it.
#[test]
fn rendered_the_whole_card_fits_the_least_window() {
    let app = Found::Elsewhere.open();
    app.resize(NARROW, 520.0);
    app.look("gruvbox", Appearance::Light, "es");
    type_key(&app, KEY);
    app.press(Key::Enter);
    let state = app.wait_for("the refusal", |state| state.page()["problem"] == true);
    for name in ["licence-message", "activate", "licence-support"] {
        assert_eq!(state.visible(name), state.whole(name), "{name}");
    }
    app.close();
}

/// The link opens the licence server's page for this app: the app itself says nothing of how keys are got.
#[test]
fn rendered_how_to_get_a_key_opens_the_licence_servers_page() {
    let app = Found::New.open();
    let state = app.wait_for("the field in use", |state| state.page()["focused"] == true);
    let page = "https://clavren.breren.com/apply?product=bounty-board";
    assert_eq!(state.page()["apply_page"], page);
    assert!(state.visible("licence-get-key").is_some());
    app.click("licence-get-key");
    let state = app.wait_for("the page", |state| !state.links().is_empty());
    assert_eq!(state.links(), [page]);
    app.close();
}
