/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.960132
+ Revised: 	2026/12/20 17:27:34.214142
*/

//! How the tab looks, in each of its states: dark and light, wide and narrow, and in the language with the longest
//! words.

use super::{
    desk::BUG,
    pages::{Found, fail, hold},
};
use bounty_board_ui_shared::harness::{App, Appearance, Key, Notches};
use serde_json::{Value, json};

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;
const HEIGHT: f32 = 820.0;

/// Compares what is shown with its baselines: dark and light, wide and narrow, and in Spanish, the language with the
/// longest words, at the least width. The pointer is out of the way, and the window is left wide and in English.
fn assert_every_look(app: &App, state: &str) {
    assert_every_look_once(app, state, |_| {});
}

/// [`assert_every_look`], once `then` was done in each look.
fn assert_every_look_once(app: &App, state: &str, then: impl Fn(&App)) {
    for (look, appearance, language, width) in [
        ("dark", Appearance::Dark, "en", WIDE),
        ("light", Appearance::Light, "en", WIDE),
        ("narrow_dark", Appearance::Dark, "en", NARROW),
        ("narrow_light", Appearance::Light, "en", NARROW),
        ("narrow_spanish", Appearance::Dark, "es", NARROW),
    ] {
        app.resize(width, HEIGHT);
        app.look("gruvbox", appearance, language);
        then(app);
        app.hover_at((f64::from(width) - 6.0, 6.0));
        app.assert_looks(
            env!("CARGO_MANIFEST_DIR"),
            &format!("players_{state}_{look}"),
        );
    }
    app.resize(WIDE, HEIGHT);
    app.look("gruvbox", Appearance::Dark, "en");
}

/// The state once `reached` holds of the card at `index`.
fn until(app: &App, index: usize, reached: impl Fn(&Value) -> bool) {
    app.wait_for("what the card is to say", |state| {
        reached(&state.page()["cards"][index])
    });
}

/// Type `text` in the field called `name`, until it has the keyboard and then until Enter was pressed.
fn type_in(app: &App, name: &str, text: &str, focused: impl Fn(&Value) -> bool) {
    app.click(name);
    until(app, 0, focused);
    app.shortcut("ctrl-a");
    app.type_text(text);
    app.press(Key::Enter);
}

#[test]
fn rendered_players_being_read() {
    let app = Found::Nobody.open_holding(&["players"]);
    assert_eq!(app.state().page()["loaded"], false);
    assert_every_look(&app, "loading");
    app.close();
}

#[test]
fn rendered_no_player_yet() {
    let app = Found::Nobody.open();
    assert_every_look(&app, "empty");
    app.close();
}

#[test]
fn rendered_a_filled_card_and_an_empty_one() {
    let app = Found::Two.open();
    assert_every_look(&app, "two");
    app.close();
}

#[test]
fn rendered_a_card_with_everything() {
    let app = Found::Everything.open();
    assert_every_look(&app, "everything");
    assert_every_look_once(&app, "everything_end", |app| {
        app.wheel("players", Notches::Down(40));
        app.wait_for("the end of the card", |state| {
            state.visible("player-1-add-rule").is_some()
        });
    });
    app.close();
}

/// One card asks whether to delete its player, who has a long name, and the other waits for the TCG+ window.
#[test]
fn rendered_a_question_and_a_sign_in() {
    let app = Found::LongName.open();
    hold(&app, "sign_in_with_window");
    app.click("player-2-sign-in");
    until(&app, 1, |card| card["account"]["state"] == "waiting");
    app.click("player-1-more");
    app.click("player-1-more-delete");
    until(&app, 0, |card| card["account"]["state"] == "asking");
    assert_every_look(&app, "asking");
    app.close();
}

#[test]
fn rendered_values_that_were_refused() {
    let app = Found::Two.open();
    for (name, text) in [
        ("email", "alba"),
        ("phone", "six"),
        ("birth_date", "23/04/2001"),
    ] {
        let element = format!("player-1-{}", name.replace('_', "-"));
        type_in(&app, &element, text, |card| {
            card["fields"][name]["focused"] == true
        });
        until(&app, 0, |card| card["fields"][name]["error"].is_string());
    }
    app.click("player-1-use-token");
    type_in(&app, "player-1-token", "nonsense", |card| {
        card["account"]["token"]["focused"] == true
    });
    until(&app, 0, |card| {
        card["account"]["token"]["problem"].is_string()
    });
    app.click_at((1172.0, 200.0)); // nowhere: no caret blinks
    until(&app, 0, |card| card["account"]["token"]["focused"] == false);
    assert_every_look(&app, "refused");
    app.close();
}

/// Nothing could be stored: what was typed stays, both countries go back to Spain, and a token field is open and empty.
#[test]
fn rendered_values_that_were_not_stored() {
    let app = Found::Two.open();
    fail(&app, "set_field");
    for picker in ["player-1-phone-country", "player-1-country"] {
        app.click(picker);
        app.wait_for("the countries", |state| {
            state.visible(&format!("{picker}-ES")).is_some()
        });
        app.type_text("portugal");
        let portugal = format!("{picker}-PT");
        app.wait_for("Portugal", |state| state.visible(&portugal).is_some());
        app.click(&portugal);
    }
    type_in(&app, "player-1-first-name", "Alma", |card| {
        card["fields"]["first_name"]["focused"] == true
    });
    app.click("player-1-use-token");
    app.click_at((1172.0, 200.0)); // nowhere: no caret blinks
    until(&app, 0, |card| {
        let fields = &card["fields"];
        let said = [
            &fields["first_name"]["error"],
            &fields["country"]["error"],
            &card["phone_country_problem"],
        ];
        said.iter().all(|said| **said == BUG) && card["account"]["token"].is_object()
    });
    let state = app.state();
    let card = &state.page()["cards"][0];
    let shown = [&card["phone_country"], &card["country"]];
    assert_eq!(shown, ["ES", "ES"], "what is stored");
    assert_eq!(card["fields"]["country"]["text"], "Spain");
    assert_every_look(&app, "not_stored");
    app.click("player-1-country-copy");
    app.wait_for("the country that is stored, copied", |state| {
        state.clipboard() == Some("Spain")
    });
    app.close();
}

#[test]
fn rendered_what_went_wrong_on_a_card() {
    let app = Found::NoAddress.open();
    fail(&app, "sign_in_with_window");
    app.click("player-1-sign-in");
    until(&app, 0, |card| card["account"]["problem"].is_string());
    app.click("player-1-test");
    until(&app, 0, |card| card["alerts"]["test_problem"].is_string());
    assert_every_look(&app, "problems");
    app.close();
}

#[test]
fn rendered_the_countries_to_pick_from() {
    let app = Found::Two.open();
    app.click("player-1-phone-country");
    app.wait_for("the list", |state| {
        state.visible("player-1-phone-country-ES").is_some()
    });
    assert_every_look(&app, "countries");
    app.type_text("narnia");
    app.wait_for("no country", |state| {
        state.whole("player-1-phone-country-ES").is_none()
    });
    assert_every_look(&app, "no_country");
    app.close();
}

/// Everything on a card that can be under way, dimmed.
#[test]
fn rendered_a_card_with_everything_under_way() {
    let app = Found::Everything.open();
    for call in [
        "sign_out",
        "send_player_test",
        "set_switch",
        "save_rule",
        "add_rule",
    ] {
        hold(&app, call);
    }
    for pressed in [
        "player-1-sign-out",
        "player-1-test",
        "rule-1-day-3",
        "player-1-add-rule",
        "player-1-email-alerts",
    ] {
        app.click(pressed);
    }
    until(&app, 0, |card| {
        let email = &card["alerts"]["channels"]["email_alerts"];
        let said = json!([
            card["account"]["signing_out"],
            card["alerts"]["testing"],
            email["saving"],
            card["rules"][0]["busy"],
        ]);
        said == json!([true, true, true, true])
    });
    assert_every_look(&app, "busy");
    app.close();
}
