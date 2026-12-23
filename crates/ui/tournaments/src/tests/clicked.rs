/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.109784
+ Revised: 	2026/12/22 12:00:24.921270
*/

//! A card's buttons and the panels they open, clicked: the ported cases of `tests/ui/test_regional_card.py`,
//! `test_going.py`, `test_types_players_prizes.py`, `test_views.py` and `test_views_state_and_map.py` that click;
//! the prize pictures are `pictures`'.

use super::made_up::page_url;
use super::pages::Found;
use super::rendered::opened;
use bounty_board_ui_shared::harness::{App, State, scratch};
use serde_json::{Value, json};

/// The hints of Ana's chips in Porto's strip, each found under the pointer, with their names.
fn chip_hints(app: &App) -> Vec<(String, String)> {
    let mut hints = Vec::new();
    for at in 0.. {
        let name = format!("strip-1-1-{at}");
        if app.state().whole(&name).is_none() {
            return hints;
        }
        app.hover(&name);
        let state = app.wait_for("the chip's hint", |state| !state.hints().is_empty());
        hints.push((name, state.hints()[0].to_owned()));
        app.hover_at((6.0, 6.0));
        app.wait_for("no hint", |state| state.hints().is_empty());
    }
    hints
}

/// Whether the chip called `name` is drawn picked: filled, where an unpicked one shows what is behind it. The pointer
/// is moved off it first, as a chip under it is filled too.
fn drawn_picked(app: &App, name: &str) -> bool {
    app.hover_at((6.0, 6.0));
    app.wait_for("no hint", |state| state.hints().is_empty());
    let chip = app.state().visible(name).expect("the chip");
    let picture = app.picture();
    let middle = (chip.top + chip.height / 2.0).round() as u32;
    let at = |x: f64| picture.get_pixel(x.round() as u32, middle).0;
    let (inside, behind) = (at(chip.left + 4.0), at(chip.left - 3.0));
    let apart = inside.iter().zip(behind).map(|(a, b)| a.abs_diff(b));
    apart.max().unwrap_or(0) > 8
}

/// The hint of the control called `name`, found under the pointer, which is then moved off it.
pub(super) fn hint_of(app: &App, name: &str) -> String {
    // Away first: a hint asked for by the pointer's last rest (such as on the button just clicked) shows a moment
    // later, and would be read as this one's.
    app.hover_at((6.0, 6.0));
    app.wait_for("no hint", |state| state.hints().is_empty());
    app.hover(name);
    let state = app.wait_for(&format!("{name}'s hint"), |state| !state.hints().is_empty());
    app.hover_at((6.0, 6.0));
    app.wait_for("no hint", |state| state.hints().is_empty());
    state.hints()[0].to_owned()
}

/// How wide the button called `name` is drawn: as wide as its words.
fn width_of(app: &App, name: &str) -> f64 {
    app.state().whole(name).expect("the button").width
}

fn register(app: &App) -> State {
    app.click("tournament-1-register");
    app.wait_for("the strip and the form", |state| {
        state.page()["cards"]["1"]["players"] == true && !state.links().is_empty()
    })
}

#[test]
fn rendered_regional_card_actions() {
    let app = opened(Found::Listed);
    let state = register(&app);
    assert_eq!(
        state.links(),
        ["https://reg.test/1"],
        "the registration form opened"
    );
    app.close();
}

#[test]
fn rendered_register_opens_the_form_and_the_players_strip() {
    let app = opened(Found::Listed);
    let state = register(&app);
    assert_eq!(state.links(), ["https://reg.test/1"]);
    assert_eq!(state.page()["saved"]["players_open"], json!([1]));
    assert!(state.visible("strip-1-close").is_some());
    app.close();
}

#[test]
fn rendered_other_buttons() {
    let app = opened(Found::Listed);
    let folder = scratch();
    app.will_save_to(&folder.path().join("one"));
    app.click("tournament-1-map");
    app.wait_for("the map asked for", |state| {
        state.page()["asked"]
            .as_array()
            .is_some_and(|asked| !asked.is_empty())
    });
    let asked = app.state().page()["asked"].clone();
    assert_eq!(
        asked,
        json!([r#"ShowOnMap(Tournament { id: 1, located: true, address: "Porto, Portugal" })"#])
    );
    let closed = width_of(&app, "tournament-1-prizes");
    app.click("tournament-1-prizes");
    let state = app.wait_for("the prizes", |state| {
        state.page()["cards"]["1"]["prizes"] == true
    });
    assert_eq!(state.page()["cards"]["1"]["prizes_button"], "Hide prizes");
    assert!(
        width_of(&app, "tournament-1-prizes") > closed,
        "drawn with its longer words"
    );
    app.click("tournament-1-calendar");
    let state = app.wait_for("the calendar of Porto", |state| {
        state.page()["calendars"] == json!([[1]])
    });
    assert_eq!(state.offered(), ["tournament.ics"]);
    app.click("tournament-1-page");
    let state = app.wait_for("the event page", |state| !state.links().is_empty());
    assert_eq!(state.links(), [page_url()]);
    app.close();
}

#[test]
fn rendered_who_is_going_button_opens_the_strip_with_a_going_chip_per_player() {
    let app = opened(Found::Listed);
    let closed = width_of(&app, "tournament-1-going");
    assert_eq!(
        app.state().page()["cards"]["1"]["going_button"],
        "Who's going"
    );
    app.click("tournament-1-going");
    let state = app.wait_for("the strip", |state| {
        state.visible("strip-1-2-going").is_some()
    });
    assert!(state.visible("strip-1-1-going").is_some());
    assert!(
        state.whole("strip-3-1-going").is_none(),
        "only that card's strip"
    );
    let porto = &state.page()["cards"]["1"];
    assert_eq!(porto["strip"], json!({"ana_op": false, "Bo": false}));
    for chip in ["strip-1-1-going", "strip-1-2-going"] {
        assert!(!drawn_picked(&app, chip), "{chip} is drawn picked");
    }
    assert_eq!(
        hint_of(&app, "strip-1-1-going"),
        "Mark ana_op as going (got a ticket)"
    );
    assert_eq!(porto["going_button"], "Hide who's going");
    assert!(width_of(&app, "tournament-1-going") > closed);
    app.click("tournament-1-going");
    let state = app.wait_for("the strip closed", |state| {
        state.whole("strip-1-1-going").is_none()
    });
    assert_eq!(state.page()["cards"]["1"]["going_button"], "Who's going");
    app.close();
}

/// Click Porto's going chip `chip`, and wait until its going line says `going` and is settled: the line follows a click
/// at once, and settles once the tournaments were read again with the choice saved.
fn flip(app: &App, chip: &str, going: &Value) -> State {
    app.click(chip);
    app.wait_for(&format!("going: {going}"), |state| {
        let porto = &state.page()["cards"]["1"];
        porto["going"] == *going && porto["going_read"] == *going
    })
}

/// `test_going.py`'s case clicked on the drawn strip, where the chips' picked look and hints are.
#[test]
fn rendered_marking_in_the_strip_shows_the_going_line_and_unmarking_hides_it() {
    let app = opened(Found::Listed);
    app.click("tournament-1-going");
    app.wait_for("the strip", |state| {
        state.visible("strip-1-1-going").is_some()
    });
    flip(&app, "strip-1-2-going", &json!("Bo"));
    let state = flip(&app, "strip-1-1-going", &json!("ana_op, Bo"));
    assert_eq!(
        state.page()["going"],
        json!([[1, 1], [1, 2], [3, 1]]),
        "saved, beside ana_op's Sydney"
    );
    assert!(
        state.visible("strip-1-1-going").is_some(),
        "the strip stays open"
    );
    assert!(
        drawn_picked(&app, "strip-1-1-going"),
        "ana_op's chip is picked"
    );
    assert_eq!(
        hint_of(&app, "strip-1-1-going"),
        "ana_op is going; click if not any more"
    );
    assert_eq!(
        app.state().page()["cards"]["2"]["going"],
        Value::Null,
        "only that tournament"
    );
    flip(&app, "strip-1-1-going", &json!("Bo"));
    let state = flip(&app, "strip-1-2-going", &Value::Null);
    assert_eq!(state.page()["going"], json!([[3, 1]]));
    for chip in ["strip-1-1-going", "strip-1-2-going"] {
        assert!(!drawn_picked(&app, chip), "{chip} is drawn picked");
    }
    app.close();
}

/// `test_regional_card.py`'s case on the drawn card: the button's words change with the panel it opens.
#[test]
fn rendered_history_button_and_panel() {
    let app = opened(Found::Listed);
    assert_eq!(app.state().page()["cards"]["1"]["history"], "History");
    let closed = width_of(&app, "tournament-1-history");
    app.click("tournament-1-history");
    let state = app.wait_for("Porto's history", |state| {
        state.page()["cards"]["1"]["history_lines"] == 1
    });
    assert_eq!(state.page()["cards"]["1"]["history"], "Hide history");
    assert!(state.visible("tournament-1-history-panel").is_some());
    assert!(width_of(&app, "tournament-1-history") > closed);
    app.click("tournament-1-history");
    let state = app.wait_for("the history closed", |state| {
        state.whole("tournament-1-history-panel").is_none()
    });
    assert_eq!(state.page()["cards"]["1"]["history"], "History");
    app.close();
}

#[test]
fn rendered_card_prizes_expand_in_place() {
    let app = opened(Found::Listed);
    app.click("tournament-1-prizes");
    let state = app.wait_for("Promotion Playmat x1", |state| {
        state.visible("prizes-1-1-0-words").is_some()
    });
    let words = &state.page()["cards"]["1"]["prize_words"];
    assert!(
        words
            .as_array()
            .is_some_and(|words| words.contains(&json!("Promotion Playmat x1"))),
        "{words}"
    );
    assert_eq!(state.page()["cards"]["1"]["prizes_button"], "Hide prizes");
    app.click("tournament-1-prizes");
    let state = app.wait_for("the prizes closed", |state| {
        state.whole("prizes-1-1-0-words").is_none()
    });
    assert_eq!(
        state.page()["cards"]["1"]["prize_words"],
        Value::Null,
        "Promotion Playmat x1 no more"
    );
    app.close();
}

#[test]
fn rendered_cards_offer_no_way_to_type_a_price() {
    let app = opened(Found::Listed);
    let state = app.state();
    let prices: Vec<&str> = state
        .names()
        .into_iter()
        .filter(|name| name.contains("price"))
        .collect();
    assert_eq!(prices, ["tournament-1-price"], "the badge alone");
    app.close();
}

#[test]
fn rendered_the_export_button_saves_the_listed_tournaments_and_a_card_saves_just_its_own() {
    let app = opened(Found::Listed);
    let folder = scratch();
    app.will_save_to(&folder.path().join("all"));
    app.click("tournaments-export");
    let state = app.wait_for("the listed ones saved", |state| state.messages().len() == 1);
    assert_eq!(state.offered(), ["tournaments.ics"]);
    assert_eq!(state.page()["calendars"], json!([[1, 3, 2, 5, 4]]));
    assert_eq!(
        state.messages(),
        [(
            false,
            "Saved 5 events to all.ics. Open it to add them to your calendar."
        )]
    );
    app.will_save_to(&folder.path().join("one"));
    app.click("tournament-1-calendar");
    let state = app.wait_for("Porto's saved", |state| state.offered().len() == 2);
    assert_eq!(state.offered()[1], "tournament.ics");
    app.wait_for("Porto's calendar", |state| {
        state.page()["calendars"][1] == json!([1])
    });
    app.close();
}

#[test]
fn rendered_register_shows_saved_players_to_copy() {
    let app = opened(Found::Listed);
    register(&app);
    let hints = chip_hints(&app);
    let (email, _) = hints
        .iter()
        .find(|(_, hint)| hint == "Copy email")
        .expect("a chip to copy the email");
    app.click(email);
    let state = app.wait_for("the email copied", |state| state.clipboard().is_some());
    assert_eq!(state.clipboard(), Some("ana@example.test"));
    assert!(
        state
            .messages()
            .iter()
            .any(|(_, text)| text.contains("Email copied")),
        "{:?}",
        state.messages()
    );
    app.click("strip-1-close");
    app.wait_for("the strip closed", |state| {
        state.whole("strip-1-close").is_none()
    });
    app.close();
}

#[test]
fn rendered_register_without_players_points_to_the_players_tab() {
    let app = opened(Found::NoPlayers);
    let state = register(&app);
    let note = state.page()["cards"]["1"]["strip_note"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(note.contains("Players tab"), "{note}");
    app.close();
}

#[test]
fn rendered_register_offers_the_full_phone_with_its_dialling_code() {
    let app = opened(Found::Listed);
    register(&app);
    let hints: Vec<String> = chip_hints(&app).into_iter().map(|(_, hint)| hint).collect();
    for wanted in ["Copy full phone", "Copy phone country code", "Copy phone"] {
        assert!(
            hints.iter().any(|hint| hint == wanted),
            "{wanted}: {hints:?}"
        );
    }
    app.close();
}
