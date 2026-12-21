/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:04.139807
+ Revised: 	2026/12/21 00:28:46.376207
*/

//! Where the user is, what they follow and the store events around them.

use super::{FOLLOWING, HEIGHT, HOME, NARROW, STORES, assert_every_look, bring};
use crate::tests::pages::Found;
use bounty_board_ui_shared::harness::{App, Appearance, Key, State};
use serde_json::{Value, json};

#[test]
fn rendered_where_and_what_is_followed() {
    let app = Found::Used.open();
    let state = app.state();
    let home = &state.page()["home"]["where"];
    assert_eq!(home, "Porto, Portugal (41.1579; -8.6291)");
    let favourites = json!(["Hobby Port", "Dragon's Lair Cards & Games", "Store 31"]);
    assert_eq!(state.page()["favourites"], favourites);
    assert_every_look(&app, "home", Some(HOME));
    app.close();
}

/// The favourites in every look, the longest name cut short in its chip; and what is said when there is none.
#[test]
fn rendered_the_favourite_stores_and_that_there_are_none() {
    let app = Found::Followed.open();
    let favourites = app.state().page()["favourites"].clone();
    assert_eq!(favourites.as_array().map(Vec::len), Some(4));
    app.resize(NARROW, HEIGHT);
    let state = bring(&app, STORES);
    let section = state.whole(STORES.0).expect("the section");
    for store in [7, 30, 31, 32] {
        for name in [
            format!("favourite-{store}"),
            format!("favourite-{store}-remove"),
        ] {
            let place = state.whole(&name).expect("drawn");
            let end = section.left + section.width;
            assert!(
                place.left > section.left && place.left + place.width < end,
                "{name}"
            );
        }
    }
    assert_every_look(&app, "favourites", Some(STORES));
    app.close();
    let app = Found::New.open();
    assert_eq!(app.state().page()["favourites"], json!([]));
    assert_every_look(&app, "no_favourites", Some(STORES));
    app.close();
}

/// The closing quotation mark of the Spanish note stood alone on a line; Japanese has no spaces to break at.
#[test]
fn regression_the_note_of_no_favourites_keeps_to_its_lines_in_every_language() {
    const LINE: f64 = 12.0 * 1.4;
    let app = Found::New.open();
    app.resize(NARROW, HEIGHT);
    for language in ["en", "es", "gl", "de", "fr", "it", "ja"] {
        app.look("gruvbox", Appearance::Dark, language);
        let state = bring(&app, STORES);
        let section = state.whole(STORES.0).expect("the section");
        let note = state.whole("stores-no-favourites").expect("the note");
        assert!(
            note.left + note.width < section.left + section.width,
            "{language}"
        );
        let lines = note.height / LINE;
        assert!((0.9..2.1).contains(&lines), "{lines} lines in {language}");
    }
    app.close();
}

/// The settings file was locked at start-up: the warning says so, and so does each field whose value can't be saved.
#[test]
fn rendered_settings_that_cannot_be_saved_say_so_in_place() {
    let app = Found::Locked.open();
    let state = app.state();
    let warning = state.page()["warning"].as_str().unwrap_or_default();
    assert!(
        warning.contains("was locked by another program"),
        "{warning}"
    );
    type_home(&app, "Vigo, Spain");
    app.click("home-set");
    let why = "the settings file was locked at start-up";
    app.wait_for("why not", |state| {
        let said = state.page()["home"]["error"].as_str();
        said.is_some_and(|said| said.contains(why))
    });
    bring(&app, STORES);
    app.click("stores-radius");
    app.wait_for("the keyboard in the field", |state| {
        state.page()["typing_number"] == "stores-radius"
    });
    app.press(Key::End);
    app.type_text("0");
    app.press(Key::Enter);
    app.wait_for("why not", |state| {
        let said = state.page()["refused"][0].as_str();
        said.is_some_and(|said| said.contains(why))
    });
    assert_every_look(&app, "locked_home", Some(HOME));
    assert_every_look(&app, "locked_stores", Some(STORES));
    app.close();
}

/// Click the element called `name`, and wait for `expected` at `place` in the saved settings.
fn click_saves(app: &App, name: &str, (place, expected): (&str, &Value)) -> State {
    app.click(name);
    app.wait_for(name, |state| {
        state.page()["saved"].pointer(place) == Some(expected)
    })
}

#[test]
fn rendered_a_followed_region_chip_is_saved() {
    let app = Found::New.open();
    bring(&app, FOLLOWING);
    let both = json!(["Europe", "North America"]);
    click_saves(&app, "region-north-america", ("/regions", &both));
    let europe = json!(["Europe"]);
    click_saves(&app, "region-north-america", ("/regions", &europe));
    app.close();
}

/// With every region followed the others' chips are out of use.
#[test]
fn rendered_following_every_region_dims_the_others() {
    let app = Found::New.open();
    bring(&app, FOLLOWING);
    let every = app.state().page()["saved"]["regions"].clone();
    assert_eq!(every, json!(["Europe"]));
    app.click("region-all");
    let all = app.wait_for("every region", |state| {
        state.page()["saved"]["regions"] != every
    });
    let all = all.page()["saved"]["regions"].clone();
    app.click("region-europe");
    assert_every_look(&app, "every_region", Some(HOME));
    assert_eq!(app.state().page()["saved"]["regions"], all);
    bring(&app, FOLLOWING);
    click_saves(&app, "region-all", ("/regions", &every));
    app.close();
}

#[test]
fn rendered_the_store_lookup_switch_is_saved() {
    let app = Found::New.open();
    bring(&app, STORES);
    for on in [false, true] {
        click_saves(&app, "stores-enabled", ("/stores/enabled", &json!(on)));
    }
    app.close();
}

#[test]
fn rendered_a_favourite_store_is_taken_away() {
    let app = Found::Used.open();
    bring(&app, STORES);
    let left = json!([7, 31]);
    let place = "/stores/favourite_stores";
    let state = click_saves(&app, "favourite-30-remove", (place, &left));
    assert_eq!(
        state.page()["favourites"],
        json!(["Hobby Port", "Store 31"])
    );
    app.close();
}

#[test]
fn rendered_clearing_home_is_saved() {
    let app = Found::Used.open();
    click_saves(&app, "home-clear", ("/home/latitude", &Value::Null));
    let state = app.wait_for("no home", |state| state.page()["home"]["place"] == "");
    assert_eq!(state.page()["home"]["where"], "Not set");
    app.close();
}

#[test]
fn rendered_pick_on_map_asks_for_the_map() {
    let app = Found::New.open();
    app.click("home-pick");
    let asked = json!(["PickHomeOnMap"]);
    app.wait_for("the question", |state| state.page()["asked"] == asked);
    app.close();
}

/// The place typed is looked up with Enter as with Set.
#[test]
fn rendered_a_place_typed_becomes_home() {
    let app = Found::Used.open();
    click_saves(&app, "home-clear", ("/home/latitude", &Value::Null));
    type_home(&app, "Vigo, Spain");
    app.press(Key::Enter);
    let found = "Vigo, Spain (42.2400; -8.7200)";
    app.wait_for("the home", |state| state.page()["home"]["where"] == found);
    app.close();
}

fn type_home(app: &App, place: &str) {
    app.click("home-place");
    app.wait_for("the field in use", |state| {
        state.page()["home"]["typing"] == true
    });
    app.type_text(place);
    app.wait_for("the place", |state| state.page()["home"]["place"] == place);
}

/// What can't be taken is said under its field, and the field beside it stays where it is.
#[test]
fn rendered_a_value_that_cannot_be_taken_says_why_in_place() {
    let app = Found::New.open();
    app.click("home-set");
    app.wait_for("why not", |state| {
        state.page()["home"]["error"] == "Type a place first"
    });
    let before = app.state().whole("stores-alert-radius");
    app.click("stores-radius");
    app.wait_for("the keyboard in the field", |state| {
        state.page()["typing_number"] == "stores-radius"
    });
    app.press(Key::End);
    app.type_text("x");
    app.press(Key::Enter);
    let state = app.wait_for("why not", |state| state.page()["refused"][0].is_string());
    assert_eq!(state.whole("stores-alert-radius"), before);
    assert_every_look(&app, "refused", Some(HOME));
    app.close();
}

/// The longest reasons, under the field they are of.
#[test]
fn rendered_a_place_that_cannot_be_found_says_why() {
    for (found, name, why) in [
        (Found::New, "not_found", "Place not found"),
        (Found::Offline, "unreachable", "The location service"),
    ] {
        let app = found.open();
        type_home(&app, "Atlantis");
        app.click("home-set");
        app.wait_for("why not", |state| {
            let said = state.page()["home"]["error"].as_str();
            said.is_some_and(|said| said.starts_with(why))
        });
        assert_every_look(&app, name, Some(HOME));
        app.close();
    }
}

/// While the place is looked up, Set is dimmed and says it is at work.
#[test]
fn rendered_while_a_place_is_looked_up_it_is_dimmed() {
    let app = Found::Held.open();
    type_home(&app, "Vigo");
    app.click("home-set");
    app.wait_for("the question", |state| {
        state.page()["home"]["locating"] == true
    });
    assert_every_look(&app, "asking_home", Some(HOME));
    app.close();
}
