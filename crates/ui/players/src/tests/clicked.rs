/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.349743
+ Revised: 	2026/12/20 16:41:33.801251
*/

//! The cards clicked and typed in: adding, filling in, copying and deleting a player.

use super::pages::{Found, hold, let_go};
use bounty_board_ui_shared::harness::{App, Key, Place, State};
use serde_json::{Value, json};

/// What the first card says of itself.
pub fn card(state: &State) -> &Value {
    &state.page()["cards"][0]
}

/// The players as stored.
fn stored(state: &State) -> &[Value] {
    let stored = state.page()["stored"].as_array();
    stored.expect("the players stored")
}

pub fn place(state: &State, name: &str) -> Place {
    let place = state.whole(name);
    place.unwrap_or_else(|| panic!("no {name}"))
}

/// Type `text` at the end of the field called `name` of the first player, and press Enter.
fn type_in(app: &App, name: &str, text: &str) {
    app.click(&format!("player-1-{}", name.replace('_', "-")));
    app.wait_for("the keyboard in the field", |state| {
        let card = card(state);
        card["fields"][name]["focused"] == true || card["account"][name]["focused"] == true
    });
    app.shortcut("ctrl-a");
    app.type_text(text);
    app.press(Key::Enter);
}

/// The first card asks whether to delete its player.
fn ask_to_delete(app: &App) -> State {
    app.click("player-1-more");
    app.click("player-1-more-delete");
    app.wait_for("the question", |state| {
        state.visible("player-1-keep").is_some()
    })
}

/// What is no email is refused and not stored; a real one is.
fn refuse_then_store_the_email(app: &App) {
    type_in(app, "email", "not-an-email");
    let state = app.wait_for("why not", |state| {
        card(state)["fields"]["email"]["error"].is_string()
    });
    assert_eq!(stored(&state)[0]["email"], "", "refused and stored anyway");
    type_in(app, "email", "ana@example.com");
    let state = app.wait_for("the email", |state| {
        let field = &card(state)["fields"]["email"];
        field["saved"] == true && field["error"].is_null()
    });
    assert_eq!(stored(&state)[0]["email"], "ana@example.com");
}

#[test]
fn test_players_tab_add_edit_validate_copy_and_delete() {
    let app = Found::Nobody.open();
    let nothing = "No players yet. Add yourself and anyone you register for.";
    assert_eq!(app.state().page()["nothing"], nothing);
    app.click("players-add");
    app.wait_for("the card", |state| stored(state).len() == 1);
    refuse_then_store_the_email(&app);
    type_in(&app, "first_name", "Ana");
    app.wait_for("the name", |state| card(state)["title"] == "Ana");
    app.click("player-1-email-copy");
    app.wait_for("the copy", |state| {
        state.messages().last() == Some(&(false, "Email copied"))
    });
    assert_eq!(app.state().clipboard(), Some("ana@example.com"));
    app.click("player-1-phone-copy");
    app.wait_for("nothing to copy", |state| {
        state.messages().last() == Some(&(true, "Phone is empty"))
    });
    assert_eq!(app.state().clipboard(), Some("ana@example.com"));
    let state = ask_to_delete(&app);
    assert_eq!(card(&state)["account"]["question"], "Delete Ana?");
    assert!(
        state.whole("player-1-more").is_none(),
        "the menu's button hides while the card asks"
    );
    app.click("player-1-keep");
    app.wait_for("the menu", |state| state.visible("player-1-more").is_some());
    assert_eq!(stored(&app.state()).len(), 1);
    ask_to_delete(&app);
    app.click("player-1-delete");
    app.wait_for("no card", |state| state.page()["cards"] == json!([]));
    assert!(stored(&app.state()).is_empty());
    app.close();
}

#[test]
fn test_add_player_adds_an_empty_card_and_row() {
    let app = Found::Two.open();
    assert!(app.state().whole("player-3").is_none());
    app.click("players-add");
    app.wait_for("a third card", |state| state.whole("player-3").is_some());
    let state = app.state();
    assert_eq!(stored(&state).len(), 3);
    assert_eq!(state.page()["cards"][2]["title"], "Unnamed player");
    app.close();
}

#[test]
fn test_a_typed_first_name_is_saved() {
    let app = Found::Two.open();
    type_in(&app, "first_name", "Ana");
    app.wait_for("the first name", |state| {
        stored(state)[0]["first_name"] == "Ana"
    });
    app.close();
}

/// Unlike a setting, a detail that was saved says nothing under its field, as in Python.
#[test]
fn unit_a_saved_field_says_nothing() {
    let app = Found::Nobody.open();
    app.click("players-add");
    app.wait_for("the card", |state| state.visible("player-1").is_some());
    let height = |state: &State| place(state, "player-1").height;
    let before = height(&app.state());
    type_in(&app, "email", "ana@example.com");
    let state = app.wait_for("the email", |state| {
        card(state)["fields"]["email"]["saved"] == true
    });
    assert!((height(&state) - before).abs() < 1.0, "a line was added");
    app.close();
}

/// Clicking elsewhere leaves a field, which stores it as Enter does.
#[test]
fn unit_a_field_left_for_another_is_saved() {
    let app = Found::Nobody.open();
    app.click("players-add");
    app.click("player-1-first-name");
    app.wait_for("the keyboard", |state| {
        card(state)["fields"]["first_name"]["focused"] == true
    });
    app.type_text("Ana");
    app.click("player-1-last-name");
    app.wait_for("the first name", |state| {
        stored(state)[0]["first_name"] == "Ana"
    });
    app.close();
}

#[test]
fn test_delete_asks_first_and_keep_keeps_the_player() {
    let app = Found::Two.open();
    ask_to_delete(&app);
    app.click("player-1-keep");
    app.wait_for("the answer", |state| state.whole("player-1-keep").is_none());
    assert_eq!(stored(&app.state()).len(), 2);
    app.close();
}

#[test]
fn test_delete_removes_the_player_once_confirmed() {
    let app = Found::Two.open();
    let state = ask_to_delete(&app);
    assert_eq!(stored(&state).len(), 2, "deleted without asking");
    app.click("player-1-delete");
    app.wait_for("the first card gone", |state| {
        state.whole("player-1").is_none()
    });
    let state = app.state();
    assert_eq!((stored(&state).len(), &card(&state)["id"]), (1, &json!(2)));
    app.close();
}

#[test]
fn test_delete_is_hidden_until_asked_for() {
    let app = Found::Two.open();
    let state = app.state();
    assert!(state.visible("player-1-more").is_some());
    for hidden in ["player-1-delete", "player-1-more-delete"] {
        assert!(state.whole(hidden).is_none(), "{hidden}");
    }
    app.close();
}

#[test]
fn test_confirming_a_delete_hides_the_tcg_plus_controls() {
    let app = Found::Two.open();
    assert!(app.state().visible("player-1-sign-in").is_some());
    let state = ask_to_delete(&app);
    for hidden in ["player-1-sign-in", "player-1-use-token"] {
        assert!(state.whole(hidden).is_none(), "{hidden}");
    }
    assert!(state.visible("player-1-delete").is_some());
    app.close();
}

#[test]
fn test_birth_date_typed_is_saved_without_a_calendar_popup() {
    let app = Found::Two.open();
    type_in(&app, "birth_date", "1999-12-31");
    let state = app.wait_for("the date", |state| {
        stored(state)[0]["birth_date"] == "1999-12-31"
    });
    assert_eq!(state.messages(), []);
    app.close();
}

/// The cards are dimmed neither by a press that is under way nor by another's: only what was pressed is.
#[test]
fn unit_a_player_is_added_once_however_often_it_is_pressed() {
    let app = Found::Nobody.open();
    hold(&app, "add_player");
    for _ in 0..3 {
        app.click("players-add");
    }
    app.wait_for("the press", |state| state.page()["adding"] == true);
    let_go(&app, "add_player");
    app.wait_for("the card", |state| {
        state.page()["adding"] == false && state.visible("player-1").is_some()
    });
    assert_eq!(stored(&app.state()).len(), 1);
    app.close();
}
