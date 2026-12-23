/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:31.348476
+ Revised: 	2026/12/21 03:12:51.831421
*/

//! The cards' details and players in on this tab: the ported cases of `tests/ui/test_store_details.py` about it.

use super::{
    made_up::{Stored, World, hobby},
    support::Shown,
};
use bounty_board_stores::{
    StoreEvent, StoreEventDetails,
    testing::{store_event, store_event_details},
};
use gpui::TestAppContext;
use serde_json::Value;

/// Python's `stocked` there: Dragon Cards (event 1) and Hobby Port (event 2) near home; event 1 has a TCG+ page with 12
/// of 16 players in, event 2 none.
fn stocked() -> World {
    let world = World::new().at_home();
    let near = StoreEvent {
        coordinates: store_event(1).coordinates,
        ..hobby().event
    };
    world.found(vec![Stored::new(store_event(1)), Stored::new(near)]);
    let page = StoreEventDetails {
        applicants: 12,
        capacity: Some(16),
        ..store_event_details(1)
    };
    world.cards.pages.known.set(1, Ok(page));
    world
}

fn card(shown: &mut Shown<'_>, id: &str) -> Value {
    shown.told()["cards"][id].take()
}

/// The texts of a card's badges of its TCG+ page, with their tone and hint.
fn page_badges(card: &Value) -> Vec<Value> {
    card["details"]["badges"]
        .as_array()
        .expect("badges")
        .clone()
}

/// Whether every card's details are closed, where the players in are said in words.
fn details_closed(shown: &mut Shown<'_>) -> bool {
    let cards = shown.told()["cards"].take();
    let cards = cards.as_object().expect("the cards").values();
    cards.clone().count() > 0
        && cards
            .into_iter()
            .all(|card| card["details"]["open"] == false)
}

fn toggle(shown: &mut Shown<'_>, event_id: i64) {
    let details = shown.tab.read_with(shown.cx, |tab, _| tab.details.clone());
    details.update(shown.cx, |details, cx| details.toggle(event_id, cx));
    shown.settle();
}

#[gpui::test]
fn test_every_card_has_a_details_button(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    for id in ["1", "2"] {
        let card = card(&mut shown, id);
        assert_eq!(
            (&card["details"]["button"], &card["details"]["open"]),
            (&"Details".into(), &false.into())
        );
    }
    // the button's own hint: `clicked::rendered_every_card_has_a_details_button`
    assert!(details_closed(&mut shown)); // no "players in" until Details opens
}

#[gpui::test]
fn test_cards_are_rebuilt_only_when_their_details_change(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    let hobby = card(&mut shown, "2");
    toggle(&mut shown, 1);
    assert_eq!(card(&mut shown, "1")["details"]["open"], true); // Dragon Cards' card: its details opened
    assert_eq!(card(&mut shown, "2"), hobby); // Hobby Port's card: unchanged
}

#[gpui::test]
fn test_store_page_cards_have_details_too(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    shown.open_store(Some(30));
    toggle(&mut shown, 2);
    let problem = card(&mut shown, "2")["details"]["problem"].take();
    let expected = "Couldn't read the event from TCG+: TCG+ no longer has this page: it may have been removed.";
    assert_eq!(problem, expected);
}

#[gpui::test]
fn test_every_upcoming_card_shows_its_players_in_without_details(cx: &mut TestAppContext) {
    let world = stocked();
    let mut shown = Shown::new(&world, cx);
    let dragon = card(&mut shown, "1");
    let badges = page_badges(&dragon);
    let players = badges
        .iter()
        .find(|badge| badge[0] == "12 / 16 players")
        .expect("the players in");
    assert!(
        players[2]
            .as_str()
            .expect("a hint")
            .starts_with("Players entered on TCG+ · read ")
    );
    assert_eq!(players[1], "Plain"); // a neutral badge until the event is full
    assert!(!dragon.to_string().contains("16 places")); // instead of the places
    let mut read = world.cards.pages.known.read_ids();
    read.sort_unstable(); // read side by side
    assert_eq!(read, [1, 2]);
    assert!(details_closed(&mut shown)); // Details closed: no "players in"
}

fn reading(card: &Value) -> bool {
    card["details"]["reading"] == true
}

#[gpui::test]
fn test_a_count_read_rebuilds_only_its_card(cx: &mut TestAppContext) {
    let world = stocked();
    let (dragon, hobby) = (world.cards.pages.hold(1), world.cards.pages.hold(2));
    let mut shown = Shown::unread(&world, cx);
    shown.tab.update(shown.cx, |tab, cx| {
        bounty_board_ui_shared::tab::Tab::refresh(tab, cx)
    });
    shown.wait_until("both pages being read", |shown| {
        let told = shown.told();
        told["loaded"] == true && reading(&told["cards"]["1"]) && reading(&told["cards"]["2"])
    });
    let (before, other) = (card(&mut shown, "1"), card(&mut shown, "2"));
    assert!(before.to_string().contains("16 places")); // not read yet: the places
    dragon.set(); // Dragon Cards' page arrives first
    shown.wait_until("Dragon Cards' page read", |shown| {
        !reading(&card(shown, "1"))
    });
    let after = card(&mut shown, "1");
    assert_ne!(after, before);
    assert!(
        page_badges(&after)
            .iter()
            .any(|badge| badge[0] == "12 / 16 players"),
        "{after}"
    );
    assert_eq!(
        card(&mut shown, "2"),
        other,
        "Hobby Port's card changed too"
    ); // its page still on the way
    hobby.set();
    shown.settle();
    let hobby = page_badges(&card(&mut shown, "2"));
    assert!(
        hobby.iter().any(|badge| badge[0] == "16 places"),
        "{hobby:?}"
    ); // its page failed: still the places
}
