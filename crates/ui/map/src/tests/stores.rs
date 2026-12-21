/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:21.449631
+ Revised: 	2026/12/21 02:55:59.249408
*/

//! Store events on the Map tab: the chip, the store pins and the store panel with its links, badges, details and entry
//! row (`tests/ui/test_map_stores.py`, `test_map_fixes.py`, `test_store_details.py`).

use super::{
    demo::{listed, located, seeded, stocked},
    made_up::World,
    support::{
        SPAIN, act, by_tip, opened, panel, pins, read, restarted, tab, tap, tip, told, wait,
        zoom_map,
    },
};
use crate::actions::Chips;
use bounty_board_check::StoreEventView;
use bounty_board_map::{Glyph, Ident};
use bounty_board_settings::SettingsRepository;
use bounty_board_stores::{
    StoreEvent, StoreEventDetails,
    testing::{NEAR, home, store_event, store_event_details},
};
use gpui::TestAppContext;
use serde_json::{Value, json};

/// The world of `tests/ui/test_map_stores.py`'s `stocked`, home set, the store events off.
fn stocked_world() -> World {
    let world = World::new(Vec::new(), stocked());
    world
        .settings
        .update(&mut |settings| settings.home = home())
        .expect("settings that save");
    world
}

/// The same with the store events on.
fn stores_on() -> World {
    let world = stocked_world();
    world
        .settings
        .update(&mut |settings| settings.view.map.stores = true)
        .expect("settings that save");
    world
}

/// The world of `tests/ui/test_store_details.py`'s `stocked`: Dragon Cards (event 1) and Hobby Port (event 2) near
/// home, store events on; event 1 has a TCG+ page with 12 of 16 players in, event 2 none.
fn details_world() -> World {
    let hobby = StoreEvent {
        store_id: 30,
        store_name: "Hobby Port".to_owned(),
        ..store_event(2)
    };
    let world = World::new(Vec::new(), vec![listed(store_event(1)), listed(hobby)]);
    world
        .settings
        .update(&mut |settings| {
            settings.home = home();
            settings.view.map.stores = true;
        })
        .expect("settings that save");
    let page = StoreEventDetails {
        applicants: 12,
        capacity: Some(16),
        ..store_event_details(1)
    };
    world.pages.set(1, Ok(page));
    world
}

/// The pins of Dragon Cards and Hobby Port (not home's, nor a tournament's).
fn store_pins(
    tab: &super::support::Shown,
    cx: &mut gpui::VisualTestContext,
) -> Vec<bounty_board_map::Pin> {
    pins(tab, cx)
        .into_iter()
        .filter(|pin| {
            let shown = tip(pin);
            shown.contains("Dragon Cards") || shown.contains("Hobby Port")
        })
        .collect()
}

/// A world of one store event, `view`, its store's panel open.
fn one_store_panel(view: StoreEventView, cx: &mut TestAppContext) -> Value {
    let world = World::new(Vec::new(), vec![view]);
    world
        .settings
        .update(&mut |settings| settings.view.map.stores = true)
        .expect("settings that save");
    let (tab, cx) = tab(&world, cx);
    act(&tab, cx, |tab, cx| tab.select(Some(Ident::Store(7)), cx));
    panel(&tab, cx)
}

/// Dragon Cards' first event, without a website.
fn plain() -> StoreEvent {
    StoreEvent {
        store_link: String::new(),
        ..store_event(1)
    }
}

#[gpui::test]
fn test_store_pins_follow_the_chip_and_it_is_remembered(cx: &mut TestAppContext) {
    let world = stocked_world();
    let (tab, cx) = tab(&world, cx);
    assert!(store_pins(&tab, cx).is_empty());
    assert!(
        !told(&tab, cx)["status"]
            .as_str()
            .expect("a status")
            .contains("store events")
    );
    act(&tab, cx, |tab, cx| tab.toggle_stores(cx));
    read(&tab, cx);
    zoom_map(&tab, 12.0, (NEAR.latitude, NEAR.longitude), cx); // close enough for the two stores' pins to stand apart
    assert_eq!(store_pins(&tab, cx).len(), 2);
    let status = told(&tab, cx)["status"]
        .as_str()
        .expect("a status")
        .to_owned();
    assert!(status.contains("3 store events at 2 stores"), "{status}");
    assert!(world.settings.current().view.map.stores);
    let again = restarted(&world, cx);
    assert!(again.read_with(cx, |tab, _| tab.choices.stores));
}

#[gpui::test]
fn test_tapping_a_store_pin_opens_its_panel(cx: &mut TestAppContext) {
    let world = stores_on();
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, 12.0, (NEAR.latitude, NEAR.longitude), cx);
    tap(&tab, "Dragon Cards", cx);
    let shown = panel(&tab, cx);
    assert_eq!(
        (&shown["kind"], &shown["title"]),
        (&json!("store"), &json!("Dragon Cards"))
    );
    let events = shown["events"].as_array().expect("its events");
    assert_eq!(events.len(), 2, "two to open in TCG+ and register for");
    assert!(
        events
            .iter()
            .all(|event| event["entry"]["chips"].is_array()),
        "{events:?}"
    );
    assert_eq!(
        events[0]["series"],
        "[October 2026] OP Store Tournament Event"
    );
    assert_eq!(shown["favourite"], false); // "Add to favourite stores"
    act(&tab, cx, |tab, cx| tab.toggle_favourite(7, cx));
    wait("the store read as a favourite", cx, |cx| {
        panel(&tab, cx)["favourite"] == true
    });
    assert_eq!(world.settings.current().stores.favourite_stores, [7]);
    act(&tab, cx, |tab, cx| tab.select(None, cx)); // the panel's close button
    assert_eq!(panel(&tab, cx), Value::Null);
}

#[gpui::test]
fn test_store_pins_are_labelled_with_the_store_and_its_next_day(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&stores_on(), cx);
    zoom_map(&tab, 14.0, (NEAR.latitude, NEAR.longitude), cx);
    let dragon = by_tip(&tab, "Dragon Cards", cx);
    assert_eq!(
        dragon.label.as_deref(),
        Some("Dragon Cards · 10 OCT +1"),
        "its second event counted"
    );
    assert_eq!(tip(&dragon), "Dragon Cards · 10 OCT 17:00 · 2 events");
    assert_eq!(dragon.glyph(), Glyph::Shop);
}

#[gpui::test]
fn test_store_places_share_a_store_pin_zoomed_out(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&stores_on(), cx);
    zoom_map(&tab, 2.0, SPAIN, cx); // Dragon Cards and Hobby Port share a spot this far out
    let [shared] = <[_; 1]>::try_from(store_pins(&tab, cx)).expect("one store pin");
    assert_eq!(shared.glyph(), Glyph::Shop);
    let expected = [
        "Dragon Cards · 10 OCT 17:00 · 2 events",
        "Hobby Port · 10 OCT 17:00",
    ];
    assert_eq!(shared.tooltip(), expected);
}

#[gpui::test]
fn test_a_store_panel_without_distance_or_website_has_no_links_row(cx: &mut TestAppContext) {
    let shown = one_store_panel(
        StoreEventView {
            distance_km: None,
            ..listed(plain())
        },
        cx,
    );
    assert_eq!(
        (&shown["distance"], &shown["website"]),
        (&Value::Null, &Value::Null)
    );
}

#[gpui::test]
fn test_a_store_panel_with_a_distance_but_no_website_shows_only_the_distance(
    cx: &mut TestAppContext,
) {
    let shown = one_store_panel(
        StoreEventView {
            distance_km: Some(12.0),
            ..listed(plain())
        },
        cx,
    );
    assert_eq!(
        (&shown["distance"], &shown["website"]),
        (&json!("12 km"), &Value::Null)
    );
}

#[gpui::test]
fn test_a_store_panel_with_a_website_links_to_it(cx: &mut TestAppContext) {
    let shown = one_store_panel(listed(store_event(1)), cx);
    assert_eq!(shown["website"], "https://dragon.test");
}

#[gpui::test]
fn test_an_event_without_a_countdown_fee_or_places_has_no_badges_row(cx: &mut TestAppContext) {
    let past = StoreEvent {
        starts_at: jiff::civil::date(2026, 9, 1)
            .at(0, 0, 0, 0)
            .in_tz("Europe/Madrid")
            .expect("a day"),
        ..store_event(1)
    };
    let quiet = StoreEvent {
        entry_fee: None,
        capacity: None,
        store_link: String::new(),
        ..past
    };
    let world = World::new(Vec::new(), vec![listed(quiet)]);
    let (tab, cx) = opened(&world, cx);
    let target = bounty_board_ui_shared::tab::MapTarget::Store {
        id: 7,
        located: true,
        address: String::new(),
    };
    tab.update(cx, |tab, cx| tab.focus(&target, cx)); // a past event shows only on its focused store's panel
    read(&tab, cx);
    assert_eq!(panel(&tab, cx)["events"][0]["badges"], json!([]));
}

#[gpui::test]
fn regression_two_stores_on_one_spot_list_in_the_panel(cx: &mut TestAppContext) {
    let hobby = StoreEvent {
        store_id: 30,
        store_name: "Hobby Port".to_owned(),
        ..store_event(4)
    };
    let world = World::new(Vec::new(), vec![listed(store_event(1)), listed(hobby)]);
    world
        .settings
        .update(&mut |settings| settings.view.map.stores = true)
        .expect("settings that save");
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, 12.0, (NEAR.latitude, NEAR.longitude), cx);
    let before = told(&tab, cx)["camera"].clone();
    let [_] = <[_; 1]>::try_from(store_pins(&tab, cx)).expect("one store pin");
    tap(&tab, "Dragon Cards", cx);
    assert_eq!(told(&tab, cx)["camera"], before, "no zoom");
    let shown = panel(&tab, cx);
    assert_eq!(shown["title"], "2 venues at this spot");
    assert_eq!(shown["rows"].as_array().map(Vec::len), Some(2));
    act(&tab, cx, |tab, cx| tab.select(Some(Ident::Store(30)), cx));
    assert_eq!(
        tab.read_with(cx, |tab, _| tab.choices.selected_store),
        Some(30)
    );
    assert_eq!(panel(&tab, cx)["title"], "Hobby Port");
}

#[gpui::test]
fn test_map_store_panel_has_details(cx: &mut TestAppContext) {
    let world = details_world();
    let (tab, cx) = tab(&world, cx);
    act(&tab, cx, |tab, cx| tab.select(Some(Ident::Store(7)), cx));
    let details = tab.read_with(cx, |tab, _| tab.details.clone());
    details.update(cx, |details, cx| details.toggle(1, cx));
    wait("the page read", cx, |cx| {
        panel(&tab, cx)["events"][0]["details"]["summary"].is_object()
    });
    let summary = panel(&tab, cx)["events"][0]["details"]["summary"].take();
    assert_eq!(
        (&summary["count"], &summary["places"]),
        (&json!("12"), &json!("/ 16"))
    );
    assert_eq!(world.settings.current().view.stores.open_details, [1]);
}

#[gpui::test]
fn test_map_panel_cards_show_players_in(cx: &mut TestAppContext) {
    let world = details_world();
    let (tab, cx) = tab(&world, cx);
    act(&tab, cx, |tab, cx| tab.select(Some(Ident::Store(7)), cx));
    let players_in = |cx: &mut gpui::VisualTestContext| {
        let badges = panel(&tab, cx)["events"][0]["badges"].take();
        badges
            .as_array()
            .is_some_and(|badges| badges.contains(&json!("12 / 16 players")))
    };
    wait("the players in", cx, players_in);
    super::support::settle(&tab, cx);
    assert_eq!(
        world.pages.read_ids(),
        [1],
        "only the store shown in the panel"
    );
}

#[gpui::test]
fn test_stores_chip_reads_store_events_when_first_switched_on(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), stocked());
    let (tab, cx) = tab(&world, cx);
    assert_eq!(world.data.with(|model| model.store_reads), 0);
    act(&tab, cx, |tab, cx| tab.toggle_stores(cx));
    wait("the store events", cx, |_| {
        world.data.with(|model| model.store_reads) == 1
    });
    super::support::settle(&tab, cx);
    assert_eq!(world.data.with(|model| model.store_reads), 1);
}

#[gpui::test]
fn regression_selecting_a_pin_lays_out_again_without_reading_the_data(cx: &mut TestAppContext) {
    let world = World::new(located(seeded()), Vec::new());
    let (tab, cx) = tab(&world, cx);
    zoom_map(&tab, 3.0, SPAIN, cx);
    let reads = |world: &World| world.data.with(|model| (model.reads, model.store_reads));
    let before = reads(&world);
    tap(&tab, "Porto", cx);
    assert_ne!(panel(&tab, cx), Value::Null);
    assert_eq!(reads(&world), before);
    act(&tab, cx, |tab, cx| {
        tab.toggle(Chips::Regions, "Oceania", cx)
    });
    assert_eq!(reads(&world), before);
    assert_eq!(pins(&tab, cx).len(), 2);
    read(&tab, cx); // a real refresh still reads
    assert_eq!(reads(&world), (before.0 + 1, before.1));
}
