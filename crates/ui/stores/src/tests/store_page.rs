/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:33.693376
+ Revised: 	2026/12/21 05:08:37.344533
*/

//! A store's page: the ported cases of `tests/ui/test_stores.py` about it, its favourite button and the note on alerts.

use super::{
    made_up::{Stored, World, hobby, stocked},
    support::Shown,
};
use crate::StoresTab;
use bounty_board_settings::SettingsRepository;
use bounty_board_stores::testing::store_event;
use gpui::TestAppContext;
use serde_json::{Value, json};

fn facts(store: &Value) -> Vec<String> {
    let facts = store["facts"].as_array().expect("the facts");
    facts
        .iter()
        .map(|fact| fact[0].as_str().expect("words").to_owned())
        .collect()
}

#[gpui::test]
fn test_store_page_shows_its_details_and_events(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    shown.open_store(Some(30));
    let told = shown.told();
    assert_eq!(
        told["rows"],
        json!(["store", "SATURDAY 10 OCTOBER", "card 2"])
    );
    let store = &told["store"];
    assert_eq!(store["name"], "Hobby Port");
    assert_eq!(store["addresses"], json!(["Rúa do Príncipe 1, 36202 Vigo"]));
    let facts = facts(store);
    let page = told.to_string();
    for fact in ["1 upcoming event", "22 km", "Store Tournament"] {
        assert!(facts.contains(&fact.to_owned()), "{fact} in {facts:?}");
    }
    for badge in ["Free", "LOTTERY"] {
        assert!(page.contains(&format!("\"{badge}\"")), "{badge}");
    }
    assert!(
        store["alerts"]
            .as_str()
            .expect("words")
            .contains("farther than your alert distance (10 km)")
    );
    assert_eq!(store["favourite"], "Add to favourite stores");
    assert_eq!(
        told["filters_shown"], false,
        "the filters stay with the list"
    );
    assert_eq!(shown.saved(&world).open_store, Some(30));
}

#[gpui::test]
fn test_store_page_lists_past_events_too(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    shown.open_store(Some(7));
    let told = shown.told();
    let facts = facts(&told["store"]);
    assert!(
        facts.contains(&"1 upcoming event".to_owned())
            && facts.contains(&"1 past event".to_owned())
    );
    assert_eq!(
        told["rows"],
        json!([
            "store",
            "SATURDAY 10 OCTOBER",
            "card 1",
            "PAST EVENTS",
            "card 3"
        ])
    );
}

fn toggle_favourite(shown: &mut Shown<'_>, store_id: i64) {
    shown.change(|tab: &mut StoresTab, cx| tab.toggle_favourite(store_id, cx));
}

#[gpui::test]
fn test_starring_from_the_store_page_marks_the_store(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    shown.open_store(Some(30));
    toggle_favourite(&mut shown, 30);
    assert_eq!(world.settings.current().stores.favourite_stores, [30]);
    let store = shown.told()["store"].take();
    assert_eq!(store["favourite"], "Favourite store");
    assert!(
        store["alerts"]
            .as_str()
            .expect("words")
            .contains("always alert you")
    );
    toggle_favourite(&mut shown, 30);
    assert!(world.settings.current().stores.favourite_stores.is_empty());
}

#[gpui::test]
fn test_back_returns_to_the_list_with_a_star_on_favourites(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    shown.open_store(Some(30));
    toggle_favourite(&mut shown, 30);
    shown.open_store(None);
    let told = shown.told();
    assert!(told["store"].is_null() && shown.saved(&world).open_store.is_none());
    assert_eq!(
        told["filters_shown"], true,
        "the filters come back with the list"
    );
    assert_eq!(told["cards"]["2"]["favourite"], true);
    shown.change(|tab, cx| tab.change(|list| list.favourites_only = true, cx));
    assert_eq!(shown.listed(), [2]);
}

#[gpui::test]
fn test_open_store_is_remembered_and_dropped_once_gone(cx: &mut TestAppContext) {
    let world = stocked();
    {
        let mut shown = Shown::new(&world, cx);
        shown.open_store(Some(30));
    }
    let mut again = Shown::new(&world, cx);
    let reopened = again.told();
    let facts = facts(&reopened["store"]);
    assert!(facts.contains(&"1 upcoming event".to_owned()), "{facts:?}");
    assert_eq!(
        reopened["filters_shown"], false,
        "the saved store's page, not the list"
    );
    world.settings(|settings| settings.view.stores.open_store = Some(999));
    let mut gone = Shown::new(&world, cx);
    let told = gone.told();
    assert!(told["store"].is_null());
    assert_eq!(told["filters_shown"], true, "the list, with its filters");
    assert_eq!(told["count"], "2 of 3 store events");
}

#[gpui::test]
fn regression_the_filters_show_until_a_saved_store_page_is_read(cx: &mut TestAppContext) {
    let world = stocked();
    world.settings(|settings| settings.view.stores.open_store = Some(30));
    {
        let mut unread = Shown::unread(&world, cx);
        let told = unread.told();
        assert_eq!(
            (&told["loaded"], &told["filters_shown"]),
            (&json!(false), &json!(true))
        );
        unread.refresh();
        let told = unread.told();
        assert_eq!(told["store"]["name"], "Hobby Port");
        assert_eq!(
            told["filters_shown"], false,
            "the filters stay with the list"
        );
    }
    world.settings(|settings| settings.view.stores.open_store = Some(999));
    let mut gone = Shown::unread(&world, cx);
    assert_eq!(gone.told()["filters_shown"], true);
    gone.refresh();
    let told = gone.told();
    assert!(told["store"].is_null());
    assert_eq!(told["filters_shown"], true);
}

fn alerts(shown: &mut Shown<'_>, store_id: i64) -> String {
    shown.open_store(Some(store_id));
    let store = shown.told()["store"].take();
    store["alerts"].as_str().expect("words").to_owned()
}

#[gpui::test]
fn test_alert_note_when_only_favourites_alert(cx: &mut TestAppContext) {
    let world = stocked();
    world.settings(|settings| settings.stores.alert_radius_km = 0);
    let mut shown = Shown::new(&world, cx);
    assert!(alerts(&mut shown, 30).contains("only favourite stores do"));
}

#[gpui::test]
fn test_alert_note_when_the_event_type_is_turned_off(cx: &mut TestAppContext) {
    let world = stocked();
    world.settings(|settings| settings.stores.alert_kinds = vec!["Pre-release".to_owned()]);
    let mut shown = Shown::new(&world, cx);
    assert!(alerts(&mut shown, 7).contains("Store Tournament events don't alert you"));
}

#[gpui::test]
fn test_alert_note_when_within_the_alert_distance(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    assert!(alerts(&mut shown, 7).contains("within your alert distance (10 km)"));
}

#[gpui::test]
fn test_a_new_kind_of_event_shows_by_name_and_alerts_as_other(cx: &mut TestAppContext) {
    let world = World::new().at_home();
    let mut cup = hobby();
    cup.event.series = "Girls Cup 2026 Vol.1".to_owned();
    world.found(vec![Stored::new(store_event(1)), cup]);
    world.settings(|settings| settings.stores.alert_kinds = vec!["Store Tournament".to_owned()]);
    let mut shown = Shown::new(&world, cx);
    let rows = shown.told()["filters"]["types"]["rows"].take();
    let names: Vec<&str> = rows
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row[0].as_str().expect("a name"))
        .collect();
    assert_eq!(names, ["All", "Store Tournament", "Girls Cup"]);
    assert!(
        shown.told()["cards"]["2"]["lead"]
            .to_string()
            .contains("\"Girls Cup\"")
    ); // its card's type badge
    assert!(alerts(&mut shown, 30).contains("Girls Cup events don't alert you"));
    world.settings(|settings| settings.stores.alert_kinds = vec!["Other".to_owned()]);
    shown.refresh();
    assert!(
        !shown.told()["store"]["alerts"]
            .as_str()
            .expect("words")
            .contains("Girls Cup events")
    ); // only the distance note
}
