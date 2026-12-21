/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.937085
+ Revised: 	2026/12/21 05:08:37.530355
*/

//! The tab as it is drawn, clicked and typed in: the ported cases of `tests/desktop/test_tournaments.py`, and its looks.

use super::pages::Found;
use bounty_board_ui_shared::harness::{App, Appearance, Key, State};
use serde_json::{Value, json};

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;

/// Compares what is shown with its baselines: dark and light, wide and narrow, and in Spanish, the language with the
/// longest words, at the least width. The pointer is out of the way, and the window is left wide and in English.
pub fn assert_every_look(app: &App, state: &str) {
    for (look, appearance, language, width) in [
        ("dark", Appearance::Dark, "en", WIDE),
        ("light", Appearance::Light, "en", WIDE),
        ("narrow_dark", Appearance::Dark, "en", NARROW),
        ("narrow_light", Appearance::Light, "en", NARROW),
        ("narrow_spanish", Appearance::Dark, "es", NARROW),
    ] {
        app.resize(width, 820.0);
        app.look("gruvbox", appearance, language);
        app.hover_at((f64::from(width) - 6.0, 6.0));
        app.assert_looks(
            env!("CARGO_MANIFEST_DIR"),
            &format!("tournaments_{state}_{look}"),
        );
    }
    app.resize(WIDE, 820.0);
    app.look("gruvbox", Appearance::Dark, "en");
}

/// The page in `found`, its tournaments read.
pub fn opened(found: Found) -> App {
    let app = found.open();
    app.wait_for("the tournaments", |state| state.page()["loaded"] == true);
    app
}

/// Waits until what was saved of `what` is `value`.
pub fn saved(app: &App, what: &str, value: &Value) -> State {
    app.wait_for(what, |state| state.page()["saved"][what] == *value)
}

/// The cities of the cards, month by month.
fn months(state: &State) -> Value {
    state.page()["months"].clone()
}

#[test]
fn rendered_tournaments_listed() {
    let app = opened(Found::Listed);
    let expected = json!([
        ["October 2026", ["Porto, Portugal", "Sydney, Australia"]],
        ["November 2026", ["Bordeaux, France", "Lyon, France"]],
        ["December 2026", ["Vigo, Spain"]],
    ]);
    assert_eq!(months(&app.state()), expected);
    assert_eq!(app.state().page()["count"], "5 of 7 tournaments");
    app.hover("tournament-1-price");
    let state = app.wait_for("the price's hint", |state| !state.hints().is_empty());
    assert!(
        state.hints()[0].contains("ticket page"),
        "{:?}",
        state.hints()
    );
    assert_every_look(&app, "listed");
    app.close();
}

#[test]
fn rendered_tournaments_opened() {
    let app = Found::Opened.open();
    app.wait_for("the history and the strip", |state| {
        let porto = &state.page()["cards"]["1"];
        porto["history_lines"] == 1 && porto["players"] == true
    });
    assert_every_look(&app, "opened");
    app.close();
}

#[test]
fn rendered_the_prize_table_and_its_pictures() {
    let app = opened(Found::Prizes);
    let state = app.wait_for("the playmat", |state| {
        state.picture("prizes-1-1-0-picture-0-image").is_some()
    });
    let playmat = state.picture("prizes-1-1-0-picture-0-image");
    assert_eq!(
        playmat,
        Some((
            "https://img.test/playmat.webp",
            "Prize picture of Promotion Playmat x1"
        ))
    );
    assert_every_look(&app, "prizes");
    app.close();
}

#[test]
fn rendered_past_tournaments_shown() {
    let app = opened(Found::PastShown);
    let expected = json!([
        ["September 2026", ["Madrid, Spain"]],
        ["December 2026", ["Vigo, Spain"]],
    ]);
    let state = app.state();
    assert_eq!(months(&state), expected);
    let cards = &state.page()["cards"];
    assert_eq!(cards["6"]["faded"], true, "Madrid is over");
    assert_eq!(
        cards["4"]["note"],
        "Registration at the store, first come first served"
    );
    assert_every_look(&app, "past_shown");
    app.close();
}

#[test]
fn rendered_removed_tournaments_shown() {
    let app = opened(Found::RemovedShown);
    let expected = json!([["November 2026", ["Lyon, France", "Milan, Italy"]]]);
    let state = app.state();
    assert_eq!(months(&state), expected);
    let milan = &state.page()["cards"]["7"];
    assert_eq!(
        (&milan["faded"], &milan["struck"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(milan["register"], false, "nothing to register for");
    assert_every_look(&app, "removed_shown");
    app.close();
}

#[test]
fn rendered_no_tournaments_yet() {
    let app = opened(Found::Empty);
    let expected = "No tournaments yet. The first check runs right after start-up.";
    assert_eq!(app.state().page()["nothing"], expected);
    assert_every_look(&app, "empty");
    app.close();
}

#[test]
fn rendered_tournaments_being_read() {
    let app = Found::Loading.open();
    assert_eq!(app.state().page()["loaded"], false);
    assert_every_look(&app, "loading");
    app.close();
}

/// Before the first read no type or region chip is drawn, as in Python: an "All" clicked then saved an empty choice over
/// the regions followed in Settings, and later starts listed nothing.
#[test]
fn regression_no_chip_can_be_clicked_before_the_first_read() {
    let app = Found::Loading.open();
    let state = app.state();
    for chips in ["tournaments-type", "tournaments-region"] {
        let drawn: Vec<&str> = state
            .names()
            .into_iter()
            .filter(|name| name.starts_with(chips))
            .collect();
        assert!(drawn.is_empty(), "{drawn:?}");
    }
    let search = state.visible("tournaments-search").expect("the search box");
    let under = search.top + search.height;
    for below in [5.0, 15.0, 25.0] {
        // where the "All" chips start once the tournaments are read, the switches still under them
        app.click_at((search.left + 16.0, under + below));
    }
    app.click("tournaments-past");
    let state = saved(&app, "show_past", &json!(true));
    let kept = &state.page()["saved"];
    assert_eq!(
        kept["regions"],
        Value::Null,
        "the regions followed stay picked"
    );
    assert_eq!(kept["types"], Value::Null, "every type stays picked");
    assert_eq!(state.page()["loaded"], false);
    app.close();
}

/// Click in the search box, and wait until a frame was drawn with the keyboard in it.
fn search(app: &App, text: &str) {
    app.click("tournaments-search");
    app.wait_for("the keyboard in the search box", |state| {
        state.page()["filters"]["searching"] == true
    });
    app.shortcut("end");
    app.type_text(text);
}

#[test]
fn rendered_the_search_narrows_the_list_and_is_saved() {
    let app = opened(Found::Listed);
    search(&app, "porto");
    app.wait_for("the query", |state| {
        state.page()["filters"]["query"] == "porto"
    });
    assert_eq!(
        app.state().page()["saved"]["query"],
        "",
        "not at every letter"
    );
    app.press(Key::Enter);
    let state = saved(&app, "query", &json!("porto"));
    assert_eq!(state.page()["count"], "1 of 7 tournaments");
    app.click("tournaments-search-clear");
    app.wait_for("no query", |state| state.page()["filters"]["query"] == "");
    app.press(Key::Enter);
    let state = saved(&app, "query", &json!(""));
    assert_eq!(
        state.page()["count"],
        "5 of 7 tournaments",
        "the full list is back"
    );
    search(&app, "zzz");
    let state = app.wait_for("nothing", |state| {
        state.visible("tournaments-nothing").is_some()
    });
    assert_eq!(
        state.page()["nothing"],
        "No tournaments match these filters."
    );
    assert_every_look(&app, "no_match");
    app.close();
}

#[test]
fn rendered_a_region_chip_hides_its_tournaments_and_is_saved() {
    let app = opened(Found::Listed);
    app.click("tournaments-region-Oceania");
    let state = saved(&app, "regions", &json!(["Europe"]));
    assert_eq!(
        state.page()["count"],
        "4 of 7 tournaments",
        "Sydney is no longer counted"
    );
    app.click("tournaments-region-Oceania");
    saved(&app, "regions", &json!(["Europe", "Oceania"]));
    app.close();
}

#[test]
fn rendered_show_past_is_saved() {
    let app = opened(Found::Listed);
    app.click("tournaments-past");
    let state = saved(&app, "show_past", &json!(true));
    assert_eq!(
        months(&state)[0],
        json!(["September 2026", ["Madrid, Spain"]])
    );
    app.click("tournaments-past");
    saved(&app, "show_past", &json!(false));
    app.close();
}

#[test]
fn rendered_prizes_open_with_their_pictures_and_close_again() {
    let app = opened(Found::Listed);
    app.click("tournament-1-prizes");
    let state = app.wait_for("the pictures", |state| {
        state.picture("prizes-1-1-0-picture-0-image").is_some()
    });
    assert_eq!(state.page()["saved"]["prizes_open"], json!([1]));
    app.click("tournament-1-prizes");
    let state = app.wait_for("no pictures", |state| {
        state.visible("prizes-1-1-0-picture-0").is_none()
    });
    assert_eq!(state.page()["saved"]["prizes_open"], json!([]));
    app.close();
}

#[test]
fn rendered_marking_a_player_as_going_is_saved() {
    let app = opened(Found::Listed);
    app.click("tournament-1-going");
    app.wait_for("the strip", |state| {
        state.visible("strip-1-1-going").is_some()
    });
    app.click("strip-1-1-going");
    let state = app.wait_for("Ana saved as going to Porto", |state| {
        state.page()["going"] == json!([[1, 1], [3, 1]])
    });
    assert_eq!(state.page()["cards"]["1"]["going"], "ana_op");
    app.click("strip-1-1-going");
    app.wait_for("Ana no longer going", |state| {
        state.page()["going"] == json!([[3, 1]])
    });
    app.close();
}
