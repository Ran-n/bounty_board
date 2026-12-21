/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:31.455762
+ Revised: 	2026/12/21 03:12:51.963431
*/

//! What the list shows: the ported cases of `tests/ui/test_stores.py` about the cards, the search and the empty list.

use super::{
    made_up::{Stored, World, stocked},
    support::Shown,
};
use bounty_board_stores::testing::store_event;
use gpui::TestAppContext;
use jiff::ToSpan;

#[gpui::test]
fn test_empty_states_explain_what_is_missing(cx: &mut TestAppContext) {
    let world = World::new();
    let mut shown = Shown::new(&world, cx);
    assert!(
        shown.told()["nothing"]
            .as_str()
            .expect("words")
            .contains("Set your home location")
    );
    world.settings(|settings| settings.home = bounty_board_stores::testing::home());
    shown.refresh();
    let nothing = shown.told()["nothing"].take();
    assert!(
        nothing
            .as_str()
            .expect("words")
            .contains("No store events within 25 km yet"),
        "{nothing}"
    );
    world.settings(|settings| settings.stores.enabled = false);
    shown.refresh();
    assert!(
        shown.told()["nothing"]
            .as_str()
            .expect("words")
            .contains("turned off")
    );
}

#[gpui::test]
fn test_cards_show_store_details_grouped_by_day(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    let told = shown.told();
    assert_eq!(
        told["rows"],
        serde_json::json!(["SATURDAY 10 OCTOBER", "card 1", "card 2"])
    ); // one day for both
    assert_eq!(told["count"], "2 of 3 store events"); // the one over is hidden
    assert_eq!(
        (&told["cards"]["1"]["store"], &told["cards"]["2"]["store"]),
        (&"Dragon Cards".into(), &"Hobby Port".into())
    );
    let text = told.to_string();
    for badge in [
        "€6 entry",
        "Free",
        "16 places",
        "LOTTERY",
        "CHANGED",
        "22 km",
        "1.3 km",
        "in 6d",
        "Store Tournament",
    ] {
        assert!(text.contains(&format!("\"{badge}\"")), "{badge} in {text}");
    }
    assert!(text.contains("\"Registration opens "), "{text}");
}

#[gpui::test]
fn test_show_past_and_search(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    shown.change(|tab, cx| tab.change(|list| list.show_past = true, cx));
    assert_eq!(shown.told()["count"], "3 of 3 store events");
    assert!(shown.saved(&world).show_past);
    shown.search("hobby");
    assert_eq!(shown.told()["count"], "1 of 3 store events");
}

#[gpui::test]
fn test_search_matches_the_event_type(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    shown.search("store tournament");
    assert_eq!(shown.told()["count"], "2 of 3 store events");
}

#[gpui::test]
fn test_a_store_without_a_website_or_position_has_neither_on_its_card_or_page(
    cx: &mut TestAppContext,
) {
    let world = World::new().at_home();
    let quiet = bounty_board_stores::StoreEvent {
        coordinates: None,
        store_link: String::new(),
        ..store_event(1)
    };
    world.found(vec![Stored::new(quiet).long_known()]);
    let mut shown = Shown::new(&world, cx);
    let card = shown.told()["cards"]["1"].take();
    assert_eq!(
        (card["website"].clone(), card["distance"].clone()),
        (false.into(), serde_json::json!([]))
    );
    shown.open_store(Some(7));
    let store = shown.told()["store"].take();
    assert_eq!(store["website"], false);
    let facts = store["facts"].to_string();
    assert!(!facts.contains("Distance from home"), "{facts}");
}

#[gpui::test]
fn test_the_new_badge_goes_after_a_week(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    shown.open_store(Some(7));
    assert!(shown.texts().contains("\"NEW\""));
    world.clock.advance((8 * 24).hours()); // the event is over by now, and its store page still lists it
    shown.refresh();
    let told = shown.told();
    assert!(
        told["rows"].to_string().contains("PAST EVENTS"),
        "{}",
        told["rows"]
    );
    assert!(!told.to_string().contains("\"NEW\""));
}
