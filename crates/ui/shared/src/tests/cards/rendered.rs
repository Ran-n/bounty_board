/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:34.407641
+ Revised: 	2026/12/20 17:50:21.822770
*/

//! The store events' cards on a real window: the ported cases of `tests/desktop/test_store_entry.py` and
//! `test_entry_refusals.py`, the hints, and how each state looks.

use super::{
    looks::{NARROW, WIDE, assert_every_look, assert_every_look_after, assert_look, tell_again},
    pages::Found,
};
use crate::harness::{App, Appearance, Key, Notches, State};
use serde_json::{Value, json};

fn entry(state: &State, event: i64) -> Value {
    state.page()["cards"][event.to_string()]["entry"].clone()
}

fn details(state: &State, event: i64) -> Value {
    state.page()["cards"][event.to_string()]["details"].clone()
}

/// Waits until `part` of the event's questionnaire is `value`.
fn asks(app: &App, event: i64, (part, value): (&str, Value)) -> State {
    let what = format!("{part} = {value}");
    app.wait_for(&what, |state| entry(state, event)[part] == value)
}

/// Opens the questionnaire of the event for `player`.
fn open_questions(app: &App, event: i64, player: i64) {
    app.click(&format!("entry-{event}-{player}"));
    asks(app, event, ("step", json!(1)));
}

#[test]
fn rendered_the_chips_of_the_players() {
    let app = Found::Entries.open();
    assert_every_look(&app, "entries");
    app.close();
}

#[test]
fn rendered_entry_row_is_labelled() {
    let app = Found::Entries.open();
    let state = app.state();
    assert_eq!(entry(&state, 1)["label"], "Register on TCG+:");
    let place = |name: &str| state.visible(name).expect("drawn");
    let (label, chip) = (place("entry-1-label"), place("entry-1-1"));
    assert!(
        label.left + label.width <= chip.left,
        "{label:?} before {chip:?}"
    );
    app.hover("entry-1-label");
    let hint = "Register on TCG+: click a player to enter them, click again to cancel";
    app.wait_for("its hint", |state| state.hints() == [hint]);
    app.hover("entry-1-1");
    let hint = "ran is registered. Click to cancel their entry";
    app.wait_for("the chip's hint", |state| state.hints() == [hint]);
    app.close();
}

/// The question, and another player's chip while TCG+ is asked for them.
#[test]
fn rendered_the_question_before_an_entry_is_withdrawn() {
    let app = Found::Entries.open();
    app.click("entry-3-2");
    app.wait_for("the wait", |state| {
        entry(state, 3)["chips"][1]["busy"] == true
    });
    app.click("entry-1-1");
    app.wait_for("the question", |state| {
        entry(state, 1) == json!({"confirm": "Cancel ran's entry?", "busy": false})
    });
    assert_every_look(&app, "confirm");
    app.click("entry-1-keep");
    app.wait_for("the chips", |state| entry(state, 1)["chips"].is_array());
    app.close();
}

#[test]
fn rendered_nobody_signed_in() {
    let app = Found::Nobody.open();
    app.click("details-2");
    app.wait_for("the problem", |state| {
        details(state, 2)["problem"].is_string()
    });
    app.click("entry-1-register");
    let state = app.wait_for("the message", |state| !state.messages().is_empty());
    assert!(state.messages()[0].1.contains("Players tab"));
    assert_every_look_after(&app, "nobody", |app| {
        tell_again(app, |app| app.click("entry-1-register"));
    });
    app.close();
}

// ------------------------------------------------------------------ the questionnaire

#[test]
fn rendered_back_brings_the_chips_back() {
    let app = Found::Required.open();
    open_questions(&app, 1, 1);
    let state = app.state();
    assert!(state.whole("entry-1-1").is_none() && state.whole("entry-1-option-0").is_some());
    app.click("entry-1-back");
    let state = app.wait_for("the chips", |state| entry(state, 1)["chips"].is_array());
    assert!(state.whole("entry-1-1").is_some() && state.whole("entry-1-option-0").is_none());
    app.close();
}

#[test]
fn rendered_previous_shows_the_earlier_answer() {
    let app = Found::Required.open();
    open_questions(&app, 1, 1);
    app.click("entry-1-option-1"); // No
    asks(&app, 1, ("question", json!("Anything to add?")));
    for _ in 0..2 {
        app.click("entry-1-previous");
        let state = asks(&app, 1, ("question", json!("Played before?")));
        assert_eq!(entry(&state, 1)["values"], json!(["No"]));
        app.click("entry-1-next");
        asks(&app, 1, ("question", json!("Anything to add?")));
    }
    app.close();
}

#[test]
fn rendered_answering_the_required_questions_lights_register_and_enters() {
    let app = Found::Required.open();
    open_questions(&app, 1, 1);
    app.hover("entry-1-register");
    let hint = "Answer the questions marked * first";
    app.wait_for("why it is dimmed", |state| state.hints() == [hint]);
    app.click("entry-1-option-1");
    let state = asks(&app, 1, ("step", json!(2)));
    assert_eq!(entry(&state, 1)["ready"], false, "lit with one answer");
    for step in [3, 4] {
        app.click("entry-1-next");
        asks(&app, 1, ("step", json!(step)));
    }
    app.click("entry-1-option-1");
    asks(&app, 1, ("ready", json!(true)));
    app.hover("entry-1-register");
    app.wait_for("no hint", |state| state.hints().is_empty());
    app.click("entry-1-register");
    let state = app.wait_for("the entry", |state| {
        entry(state, 1)["chips"][0]["look"] == "entered"
    });
    let messages = state.messages();
    let (_, said) = messages.last().expect("a message");
    assert!(said.starts_with("ran is registered at"), "{said}");
    app.close();
}

/// The text and the number question take the keyboard as they open.
#[test]
fn rendered_the_questionnaire_one_question_at_a_time() {
    let app = Found::Asking.open();
    open_questions(&app, 1, 1);
    open_questions(&app, 2, 2);
    app.type_text("often");
    asks(&app, 2, ("error", json!("Enter a number")));
    assert_every_look(&app, "questions");
    app.click("entry-2-next");
    asks(&app, 2, ("step", json!(2)));
    app.type_text("Trafalgar Law");
    asks(&app, 2, ("values", json!(["Trafalgar Law"])));
    app.press(Key::Enter);
    app.click("entry-1-option-0");
    for step in [3, 4] {
        app.click("entry-1-next");
        asks(&app, 1, ("step", json!(step)));
    }
    app.click("entry-1-option-0");
    app.click("entry-1-option-2");
    asks(&app, 1, ("values", json!(["Red", "Green"])));
    let state = asks(&app, 2, ("step", json!(2)));
    assert_eq!(entry(&state, 2)["ready"], false, "19 is missing: {state:?}");
    assert_every_look(&app, "answered");
    app.click("entry-1-register");
    asks(&app, 1, ("busy", json!(true)));
    assert_every_look(&app, "sending");
    app.close();
}

// ------------------------------------------------------------------ refusals

/// The longest texts are German ones.
#[test]
fn rendered_a_clash_names_the_other_entry_in_full() {
    const CLASH: &str = "ran ist bereits bei Hobby Port, Sa. 10. Okt. · 18:30 angemeldet, das weniger als 2 Stunden vor \
                         oder nach Dragon Cards, Sa. 10. Okt. · 17:00, beginnt. TCG+ erlaubt nur eine Anmeldung pro \
                         Zeitraum: Melde ran zuerst dort ab.";
    let app = Found::Clash.open();
    app.look("gruvbox", Appearance::Dark, "de");
    app.click("entry-1-1");
    let state = app.wait_for("the message", |state| !state.messages().is_empty());
    assert_eq!(state.messages(), [(true, CLASH)]);
    let chips = &entry(&state, 1)["chips"];
    assert_eq!(chips[0]["look"], "enter", "it is not entered: {chips}");
    for (look, appearance, width) in [
        ("dark", Appearance::Dark, WIDE),
        ("narrow_light", Appearance::Light, NARROW),
    ] {
        app.resize(width, 820.0);
        app.look("gruvbox", appearance, "de");
        assert_look(&app, &format!("clash_german_{look}"));
    }
    app.close();
}

// ------------------------------------------------------------------ details

/// Whether the event's open details are there, with no read of it left: "Refresh" is dimmed until then.
fn is_read(state: &State, event: i64) -> bool {
    let details = details(state, event);
    details["summary"].is_object() && details["reading"] == false
}

/// The first step with the weekly shortcuts, then everything.
#[test]
fn rendered_the_details_in_two_steps() {
    let app = Found::Entries.open();
    app.click("details-1");
    app.wait_for("the first step", |state| is_read(state, 1));
    assert_every_look(&app, "details");
    app.click("details-1-more");
    app.wait_for("the second step", |state| {
        details(state, 1)["more"].is_object()
    });
    let to_the_end = |app: &App| {
        app.wheel("cards", Notches::Down(40));
    };
    assert_every_look_after(&app, "details_more", to_the_end);
    app.close();
}

/// Waits for the hint under the pointer on `part`.
fn says(app: &App, part: &str, hint: &str) {
    app.hover(part);
    app.wait_for(hint, |state| state.hints() == [hint]);
}

#[test]
fn rendered_the_details_say_what_each_button_does() {
    let app = Found::Nobody.open();
    let everything =
        "Everything TCG+ shows about this event: players entered, format, conditions and notes";
    says(&app, "details-1", everything);
    app.click("details-1");
    app.wait_for("the first step", |state| is_read(state, 1));
    let more = "Team size, phone, the store's conditions and notes, the event's description and its changes";
    says(&app, "details-1-more", more);
    says(&app, "details-1-refresh", "Read the event from TCG+ again");
    app.click("details-1-more");
    app.wait_for("the banner", |state| {
        state.whole("details-1-banner").is_some()
    });
    says(&app, "details-1-banner", "View bigger");
    says(&app, "entry-1-register", "Register on Bandai TCG+");
    says(
        &app,
        "store-1-favourite",
        "Favourite stores' events always alert you, whatever the distance",
    );
    app.close();
}

#[test]
fn rendered_the_banner_enlarged_in_place() {
    let app = Found::Nobody.open();
    app.click("details-1");
    app.wait_for("the first step", |state| is_read(state, 1));
    app.click("details-1-more");
    app.wait_for("the banner", |state| {
        state.whole("details-1-banner").is_some()
    });
    // 600 x 150, and 96 high whatever its shape
    app.wait_for("the banner's shape", |state| {
        let banner = state.whole("details-1-banner").expect("drawn");
        (banner.width - 384.0).abs() < 1.0 && (banner.height - 96.0).abs() < 1.0
    });
    app.click("details-1-banner");
    let state = app.wait_for("the banner, big", |state| {
        details(state, 1)["banner"] == true
    });
    let picture = state.picture("details-1-banner-image");
    let (source, label) = picture.expect("the banner");
    assert_eq!(source, "https://files.test/banner.png");
    assert!(label.starts_with("Banner of "), "{label}");
    assert_every_look(&app, "banner");
    app.close();
}

/// A full event, a lottery that hides its places, and a page on its way.
#[test]
fn rendered_a_full_event_a_lottery_and_one_being_read() {
    let app = Found::Pages.open();
    for event in [1, 2] {
        app.wait_for("its count", |state| {
            details(state, event)["reading"] == false
        });
        app.click(&format!("details-{event}"));
        app.wait_for("its details", |state| is_read(state, event));
        if event == 1 {
            assert_every_look(&app, "full");
        }
    }
    let show_the_rest = |app: &App| {
        app.wheel("cards", Notches::Down(40));
    };
    show_the_rest(&app);
    app.click("details-3");
    app.wait_for("the wait", |state| details(state, 3)["open"] == true);
    assert_every_look_after(&app, "pages", show_the_rest);
    app.close();
}
