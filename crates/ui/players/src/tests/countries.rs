/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.472897
+ Revised: 	2026/12/21 12:37:02.166210
*/

//! The two country pickers inside their fields, the phone's and the player's: hovered, opened, searched and picked from.

use super::pages::Found;
use bounty_board_ui_shared::harness::{App, Key, State};
use serde_json::Value;

/// A picker: its name, its hint, what is stored under, and what picking Portugal stores.
struct Picker {
    name: &'static str,
    hint: &'static str,
    stored: &'static str,
    portugal: &'static str,
}

const PHONE: Picker = Picker {
    name: "player-1-phone-country",
    hint: "Phone's country",
    stored: "phone_country",
    portugal: "PT",
};
const COUNTRY: Picker = Picker {
    name: "player-1-country",
    hint: "Pick the country",
    stored: "country",
    portugal: "Portugal",
};
const BOTH: [Picker; 2] = [PHONE, COUNTRY];

impl Picker {
    fn part(&self, part: &str) -> String {
        format!("{}-{part}", self.name)
    }

    fn is_open(&self, state: &State) -> bool {
        state.visible(&self.part("list")).is_some()
    }

    /// Open the list, until its rows are there.
    fn open(&self, app: &App) -> State {
        app.click(self.name);
        app.wait_for("the list", |state| {
            self.is_open(state) && self.rows(state).len() > 5
        })
    }

    fn shut(&self, app: &App) -> State {
        app.wait_for("the list shut", |state| !self.is_open(state))
    }

    /// The codes of the countries in the open list, those out of sight not drawn.
    fn rows(&self, state: &State) -> Vec<String> {
        let names = state.names().into_iter();
        let codes = names.filter_map(|name| name.strip_prefix(&self.part("")).map(str::to_owned));
        let code = |name: &String| name.len() == 2 && name.chars().all(char::is_uppercase);
        codes.filter(code).collect()
    }

    /// Type `text` in the open list's search, until it leaves only the country `code`; the search field shows it.
    fn search(&self, app: &App, text: &str, code: &str) -> State {
        app.type_text(text);
        let state = app.wait_for("what was found", |state| self.rows(state) == [code]);
        let typed = state.text(&self.part("search"));
        assert!(
            typed.is_some_and(|typed| typed.ends_with(text)),
            "{typed:?}"
        );
        assert_eq!(state.composing(&self.part("search")), None);
        state
    }

    /// What is stored of the first player.
    fn stored<'a>(&self, state: &'a State) -> &'a Value {
        &state.page()["stored"][0][self.stored]
    }
}

#[test]
fn test_hovering_a_picker_does_not_open_its_menu() {
    let app = Found::Two.open();
    for picker in BOTH {
        app.hover(picker.name);
        let state = app.wait_for("its hint", |state| state.hints() == [picker.hint]);
        assert!(!picker.is_open(&state), "{}", picker.name);
    }
    app.close();
}

#[test]
fn test_clicking_a_picker_opens_its_menu_and_escape_shuts_it() {
    let app = Found::Two.open();
    for picker in BOTH {
        picker.open(&app);
        app.press(Key::Escape);
        picker.shut(&app);
    }
    app.close();
}

#[test]
fn test_clicking_outside_shuts_an_open_menu() {
    let app = Found::Two.open();
    for picker in BOTH {
        picker.open(&app);
        app.click_at((40.0, 700.0)); // where the rail has nothing
        picker.shut(&app);
    }
    app.close();
}

#[test]
fn test_hovering_the_other_picker_while_a_menu_is_open_leaves_it_shut() {
    let app = Found::Two.open();
    PHONE.open(&app);
    app.hover(COUNTRY.name);
    let before = app.state().frame();
    app.look(
        "gruvbox",
        bounty_board_ui_shared::harness::Appearance::Dark,
        "en",
    );
    let state = app.wait_for("another frame", |state| state.frame() > before);
    assert!(PHONE.is_open(&state) && !COUNTRY.is_open(&state));
    app.close();
}

#[test]
fn test_picking_a_searched_country_saves_it_and_shuts_the_menu() {
    let app = Found::Two.open();
    for picker in BOTH {
        picker.open(&app);
        picker.search(&app, "portugal", "PT");
        app.click(&picker.part("PT"));
        picker.shut(&app);
        app.wait_for("the country", |state| {
            picker.stored(state) == picker.portugal
        });
    }
    let state = app.state();
    let card = &state.page()["cards"][0];
    let shown = ["phone_country", "country", "dial_code"].map(|name| &card[name]);
    assert_eq!(shown, ["PT", "PT", "+351"]);
    app.close();
}

#[test]
fn test_phone_country_picker_sits_inside_the_phone_field() {
    let app = Found::Two.open();
    let state = app.state();
    let field = state.whole("player-2-phone").expect("the phone");
    let picker = state
        .whole("player-2-phone-country")
        .expect("its country's");
    assert_eq!(
        (picker.left, picker.top, picker.height),
        (field.left, field.top, field.height)
    );
    assert!(picker.width < field.width / 2.0);
    let card = &state.page()["cards"][1];
    assert_eq!(card["phone_country"], Value::Null, "a globe then");
    assert_eq!(card["dial_code"], Value::Null);
    app.close();
}

#[test]
fn test_phone_country_picker_saves_the_country_and_shows_its_code() {
    let app = Found::Two.open();
    PHONE.open(&app);
    PHONE.search(&app, "canad", "CA");
    app.press(Key::Enter); // as a click on it does
    PHONE.shut(&app);
    let state = app.wait_for("Canada", |state| PHONE.stored(state) == "CA");
    let card = &state.page()["cards"][0];
    assert_eq!([&card["phone_country"], &card["dial_code"]], ["CA", "+1"]);
    assert_eq!(card["phone_country_problem"], Value::Null);
    assert_eq!(card["fields"]["phone"]["error"], Value::Null);
    app.close();
}

/// A country is found by its dialling code too, as the search of the phone's list says in Python.
#[test]
fn unit_a_phone_country_is_found_by_its_dialling_code() {
    let app = Found::Two.open();
    PHONE.open(&app);
    PHONE.search(&app, "+351", "PT");
    app.close();
}

#[test]
fn test_phone_country_search_is_cleared_when_the_menu_reopens() {
    let app = Found::Two.open();
    PHONE.open(&app);
    PHONE.search(&app, "canad", "CA");
    app.press(Key::Escape);
    PHONE.shut(&app);
    let state = PHONE.open(&app);
    assert!(PHONE.rows(&state).len() > 5, "the whole list again");
    app.close();
}

/// Only the rows near those in sight are ever made.
#[test]
fn test_country_menus_hold_no_rows_until_opened_and_drop_them_on_close() {
    let app = Found::Two.open();
    let none: [&str; 0] = [];
    assert_eq!(PHONE.rows(&app.state()), none);
    let open = PHONE.rows(&PHONE.open(&app)).len();
    assert!((5..60).contains(&open), "{open} rows");
    app.press(Key::Escape);
    let state = PHONE.shut(&app);
    assert_eq!(PHONE.rows(&state), none);
    app.close();
}

/// In Python the menu's closing could overtake the click that caused it; here the press picks, and then it shuts.
#[test]
fn test_a_click_that_arrives_just_after_the_menu_shuts_still_picks_the_country() {
    let app = Found::Two.open();
    PHONE.open(&app);
    PHONE.search(&app, "portugal", "PT");
    app.click(&PHONE.part("PT"));
    app.press(Key::Escape);
    app.wait_for("Portugal", |state| PHONE.stored(state) == "PT");
    PHONE.shut(&app);
    app.close();
}

#[test]
fn test_reopening_a_menu_before_its_rows_go_keeps_them() {
    let app = Found::Two.open();
    PHONE.open(&app);
    app.press(Key::Escape);
    app.click(PHONE.name); // at once, without waiting for it to shut
    let state = app.wait_for("the list again", |state| PHONE.rows(state).len() > 5);
    assert!(PHONE.is_open(&state));
    app.close();
}

#[test]
fn test_a_players_page_stays_small_however_many_players() {
    let app = Found::Many.open();
    let state = app.state();
    let cards = state.page()["cards"].as_array().map(Vec::len);
    assert_eq!(cards, Some(40));
    let names = state.names().into_iter();
    let drawn = names.filter(|name| name.ends_with("-phone-country"));
    let drawn = drawn.count();
    assert!((2..10).contains(&drawn), "{drawn} cards drawn");
    assert!(PHONE.rows(&state).is_empty() && COUNTRY.rows(&state).is_empty());
    app.close();
}

/// The flag has the room it always has, in a picker as high as its field; the pictures in `looks` show it.
#[test]
fn test_phone_country_flag_is_small_and_not_stretched_by_the_field() {
    let app = Found::Two.open();
    let state = app.state();
    let picker = state.whole(PHONE.name).expect("the picker");
    let picture = app.picture();
    let colour = |x: f64, y: f64| {
        let [red, green, blue] = picture.get_pixel(x as u32, y as u32).0;
        (red > 150 && green < 60 && blue < 60) || (red > 200 && green > 150 && blue < 80)
    };
    let (_, middle) = picker.centre();
    let across =
        (0..picker.width as u32).filter(|x| colour(picker.left + f64::from(*x), middle - 5.0));
    let down = (0..picker.height as u32)
        .filter(|y| colour(picker.left + 14.0, picker.top + f64::from(*y)));
    let (width, height) = (across.count(), down.count());
    assert!((18..=23).contains(&width), "{width} wide");
    assert!((12..=17).contains(&height), "{height} high");
    app.close();
}

#[test]
fn test_country_is_picked_from_the_list_not_typed() {
    let app = Found::Two.open();
    app.click("player-2-country-name");
    app.type_text("Narnia"); // nothing takes it
    app.click("player-2-country");
    app.wait_for("the list", |state| {
        state.visible("player-2-country-AF").is_some()
    });
    app.type_text("spain");
    let state = app.wait_for("Spain alone", |state| {
        state.whole("player-2-country-AF").is_none()
            && state.visible("player-2-country-ES").is_some()
    });
    let code = state.whole("player-2-country-ES-note");
    assert!(code.is_none(), "no dialling code");
    app.click("player-2-country-ES");
    let state = app.wait_for("Spain", |state| {
        state.page()["stored"][1]["country"] == "Spain"
    });
    let card = &state.page()["cards"][1];
    let field = &card["fields"]["country"];
    assert_eq!([&field["text"], &card["country"]], ["Spain", "ES"]);
    assert_eq!(field["error"], Value::Null);
    app.close();
}
