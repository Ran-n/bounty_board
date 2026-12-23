/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:31.169028
+ Revised: 	2026/12/21 05:08:37.370292
*/

//! The buttons of the cards, of a store's page and of the filters, clicked on a real window: the cases of
//! `tests/ui/test_stores.py` and `test_store_entry.py` that need the cards' own buttons.

use super::{
    pages::{Found, REFRESH},
    rendered::{cards, listed, saved},
};
use serde_json::{Value, json};

#[test]
fn rendered_store_page_buttons_open_map_and_website() {
    let app = listed();
    app.click("store-2");
    saved(&app, "open_store", &json!(30));
    app.click("store-map");
    app.wait_for("the Map tab asked for", |state| {
        state.page()["asked"]
            .as_array()
            .is_some_and(|asked| asked.len() == 1)
    });
    let state = app.state();
    let address = "Rúa do Príncipe 1, 36202 Vigo";
    assert_eq!(
        state.page()["asked"],
        json!([{"store": 30, "located": true, "address": address}])
    );
    app.click("store-website");
    app.wait_for("the website opened", |state| {
        state.links() == ["https://dragon.test"]
    });
    app.close();
}

#[test]
fn rendered_card_buttons_open_tcg_plus_maps_and_history() {
    let app = listed();
    app.click("event-1-tcg-plus");
    app.click("event-1-map");
    app.click("event-1-website");
    let state = app.wait_for("both pages opened", |state| state.links().len() == 2);
    // the Map button never goes to Google Maps by itself
    assert_eq!(
        state.links(),
        [
            "https://www.bandai-tcg-plus.com/event/1",
            "https://dragon.test"
        ]
    );
    assert_eq!(state.page()["asked"][0]["store"], 7);
    assert_eq!(state.page()["cards"]["1"]["history_button"], "History");
    app.click("event-1-history");
    let state = app.wait_for("the history", |state| {
        !state.page()["cards"]["1"]["history"].is_null()
    });
    let card = &state.page()["cards"]["1"];
    assert!(card["history"].to_string().contains("Entry fee: €5 → €6"));
    assert_eq!(card["history_button"], "Hide history");
    app.click("event-1-history");
    let state = app.wait_for("the history closed", |state| {
        state.page()["cards"]["1"]["history"].is_null()
    });
    assert_eq!(state.page()["cards"]["1"]["history_button"], "History");
    app.close();
}

#[test]
fn rendered_type_menu_rows_stay_open_and_are_changed_in_place() {
    let app = listed();
    // test_type_menu_filters_and_is_remembered's first check: the types are one menu, not a row of chips
    let state = app.state();
    let types = ["Store Tournament", "Pre-release", "Pirates Party"];
    let drawn = state.names();
    let chips: Vec<&&str> = drawn
        .iter()
        .filter(|name| types.iter().any(|kind| name.contains(kind)))
        .collect();
    assert!(chips.is_empty(), "a type drawn outside its menu: {chips:?}");
    assert!(state.visible("stores-type").is_some(), "the menu's button");
    app.click("stores-type");
    app.wait_for("the menu", |state| {
        state.visible("stores-type-Pirates Party").is_some()
    });
    app.click("stores-type-Pirates Party");
    let state = app.wait_for("Hobby Port's party left out", |state| cards(state) == [1]);
    let row = state.visible("stores-type-Pirates Party");
    assert!(row.is_some(), "the menu closed");
    let rows = state.page()["filters"]["types"]["rows"].clone();
    assert_eq!(rows[2], json!(["Pirates Party", 1, "No"]));
    app.shortcut(REFRESH);
    let state = app.wait_for("read again", |state| {
        let page = state.page();
        page["refreshes"] == 1
            && page["reading"] == false
            && !page["cards"].to_string().contains("\"reading\":true")
    });
    assert_eq!(
        state.visible("stores-type-Pirates Party"),
        row,
        "the menu was closed or rebuilt by the read"
    );
    assert_eq!(state.page()["filters"]["types"]["rows"], rows);
    assert_eq!(cards(&state), [1]);
    app.close();
}

#[test]
fn rendered_cards_have_no_star_button_only_a_store_link() {
    let app = listed();
    let state = app.state();
    let names = state.names();
    let on_cards = |name: &&&str| !name.starts_with("stores-"); // the filters' own aside
    let stars: Vec<&&str> = names
        .iter()
        .filter(on_cards)
        .filter(|name| name.contains("star") || name.contains("favourite"))
        .collect();
    assert!(stars.is_empty(), "{stars:?}");
    let own: Vec<&str> = names
        .iter()
        .copied()
        .filter(|name| {
            let ours = ["event-1-", "store-1", "details-1", "entry-1-"];
            ours.iter().any(|start| name.starts_with(start))
        })
        .collect();
    assert_eq!(own, CARD_ONE, "a control of its own on the card");
    let top = |name: &str| state.whole(name).expect(name).top;
    assert!(
        top("store-1") < top("store-2"),
        "the links in the cards' order"
    );
    let links: Vec<Value> = cards(&state)
        .iter()
        .map(|id| state.page()["cards"][id.to_string()]["store"].clone())
        .collect();
    assert_eq!(links, ["Dragon Cards", "Hobby Port"]);
    app.close();
}

/// Everything on Dragon Cards' card with a name of the tab's: its link, its lines, its badges and its buttons.
const CARD_ONE: [&str; 18] = [
    "details-1",
    "entry-1-1",
    "entry-1-label",
    "event-1-address",
    "event-1-badge-0",
    "event-1-badge-1",
    "event-1-distance",
    "event-1-history",
    "event-1-map",
    "event-1-tag-0",
    "event-1-tag-1",
    "event-1-tag-2",
    "event-1-tag-3",
    "event-1-tag-4",
    "event-1-tcg-plus",
    "event-1-website",
    "store-1",
    "store-1-words",
];

#[test]
fn rendered_back_returns_to_the_list_with_a_star_on_favourites() {
    let app = listed();
    app.click("store-2");
    app.wait_for("the store's page", |state| {
        state.visible("store-favourite").is_some()
    });
    app.click("store-favourite");
    saved(&app, "favourite_stores", &json!([30]));
    app.click("store-back");
    saved(&app, "open_store", &Value::Null);
    let state = app.wait_for("the star", |state| state.visible("event-2-star").is_some());
    let (star, link) = (
        state.whole("event-2-star").expect("the star"),
        state.whole("store-2").expect("the link"),
    );
    let inside = star.left >= link.left
        && star.top >= link.top
        && star.left + star.width <= link.left + link.width
        && star.top + star.height <= link.top + link.height;
    assert!(
        inside,
        "the star {star:?} outside Hobby Port's link {link:?}"
    );
    assert!(
        state.whole("event-1-star").is_none(),
        "Dragon Cards is no favourite"
    );
    app.click("stores-favourites");
    app.wait_for("Hobby Port alone", |state| cards(state) == [2]);
    app.close();
}

#[test]
fn rendered_a_store_without_a_website_or_position_has_neither_on_its_card_or_page() {
    let app = Found::Quiet.open();
    let state = app.state();
    assert!(
        state.visible("event-1-tcg-plus").is_some(),
        "{:?}",
        state.names()
    );
    for name in ["event-1-website", "event-1-distance"] {
        assert!(state.whole(name).is_none(), "{name} drawn");
    }
    app.click("store-1");
    let state = app.wait_for("the store's page", |state| {
        state.visible("store-map").is_some()
    });
    assert!(state.whole("store-website").is_none(), "a Website button");
    let facts = state.page()["store"]["facts"].to_string();
    assert!(!facts.contains("Distance from home"), "{facts}");
    app.close();
}

#[test]
fn rendered_every_card_has_a_details_button() {
    let app = listed();
    let state = app.state();
    assert_eq!(state.page()["cards"]["1"]["details"]["button"], "Details");
    assert!(!state.page().to_string().contains("players in"));
    for id in [1, 2] {
        app.hover_at((app.state().size()[0] - 6.0, 6.0)); // away from every hint
        app.wait_for("no hint", |state| state.hints().is_empty());
        let button = format!("details-{id}");
        assert!(state.visible(&button).is_some(), "no {button}");
        app.hover(&button);
        let state = app.wait_for("its hint", |state| !state.hints().is_empty());
        let hint = state.hints()[0].to_owned();
        assert!(hint.starts_with("Everything TCG+ shows"), "{hint}");
    }
    app.close();
}

#[test]
fn rendered_cancelling_while_filtered_removes_the_card() {
    let app = listed();
    app.click("stores-registered");
    app.wait_for("the players", |state| {
        state.visible("stores-registered-1").is_some()
    });
    app.click("stores-registered-1");
    saved(&app, "registered", &json!("1"));
    app.wait_for("ran's event alone", |state| cards(state) == [1]);
    app.click("entry-1-1");
    app.wait_for("asked to confirm", |state| {
        state.visible("entry-1-cancel").is_some()
    });
    app.click("entry-1-cancel");
    let state = app.wait_for("the card gone", |state| cards(state).is_empty());
    assert_eq!(
        state.page()["nothing"],
        "No events with these players registered."
    );
    app.close();
}
