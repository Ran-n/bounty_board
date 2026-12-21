/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:32.096952
+ Revised: 	2026/12/20 17:50:21.460482
*/

//! Entering a player from a card's chip, and withdrawing them again.

use super::{
    made_up::{ANA, RAN, World, hobby_port},
    shown::Shown,
};
use crate::messages::Kind;
use bounty_board_entries::{EntryConditions, Question, QuestionKind, Questionnaire};
use bounty_board_stores::{
    StoreEvent,
    testing::{in_madrid, store_event},
};
use gpui::TestAppContext;
use jiff::civil::date;
use serde_json::json;
use std::collections::BTreeSet;

/// What was asked of TCG+ for a player: `("register", "Ana", 1)`.
pub fn call(action: &str, name: &str, event_id: i64) -> (String, String, i64) {
    (action.to_owned(), name.to_owned(), event_id)
}

#[gpui::test]
fn test_nobody_signed_in_register_says_where_to_sign_in(cx: &mut TestAppContext) {
    let world = World::new(&[]);
    let gone = StoreEvent {
        cancelled: true,
        store_name: "Gone Cards".to_owned(),
        ..store_event(3)
    };
    let over = StoreEvent {
        starts_at: in_madrid(date(2026, 10, 3).at(17, 0, 0, 0)),
        ..store_event(4)
    };
    world.list(vec![over, store_event(1), hobby_port(), gone]);
    let mut shown = Shown::new(world, cx);
    for (event, offered) in [(1, true), (2, true), (3, false), (4, false)] {
        let register = format!("entry-{event}-register");
        assert_eq!(shown.has(&register), offered, "event {event}");
    }
    assert_eq!(shown.entry(1), json!("sign in first"));
    assert_eq!(shown.entry(3), json!("nothing"));
    shown.click("entry-1-register");
    let told = shown.told();
    assert!(
        matches!(told.as_slice(), [(Kind::Failure, text)] if text.contains("Players tab")),
        "{told:?}"
    );
    assert_eq!(shown.world.calls(), []);
}

#[gpui::test]
fn test_one_chip_per_signed_in_player(cx: &mut TestAppContext) {
    let mut shown = Shown::new(World::new(&[ANA]), cx);
    for event in [1, 2] {
        assert!(shown.chip_of(event, ANA).is_some() && shown.chip_of(event, RAN).is_none());
        assert!(!shown.has(&format!("entry-{event}-register")));
    }
    assert_eq!(shown.chip(1, ANA)["hint"], "Register ana on Bandai TCG+");
}

#[gpui::test]
fn test_register_and_cancel_one_player(cx: &mut TestAppContext) {
    let mut shown = Shown::new(World::both(), cx);
    shown.click("entry-1-2");
    assert_eq!(shown.world.calls(), [call("register", "Ana", 1)]);
    let message = shown.message();
    assert!(
        message.starts_with("ana is registered at Dragon Cards, Sat 10 Oct"),
        "{message}"
    );
    let ana = shown.chip(1, ANA);
    assert_eq!(ana["look"], "entered");
    assert_eq!(
        ana["hint"],
        "ana is registered. Click to cancel their entry"
    );
    assert_eq!(shown.look(1, RAN), "enter");

    shown.click("entry-1-2"); // asks first
    assert_eq!(
        shown.entry(1),
        json!({"confirm": "Cancel ana's entry?", "busy": false})
    );
    assert_eq!(shown.world.calls().len(), 1);
    shown.click("entry-1-keep");
    assert_eq!(shown.look(1, ANA), "entered");

    shown.click("entry-1-2");
    shown.click("entry-1-cancel");
    assert_eq!(shown.world.calls()[1..], [call("cancel", "Ana", 1)]);
    let message = shown.message();
    assert!(
        message.starts_with("ana's entry at Dragon Cards"),
        "{message}"
    );
    assert_eq!(shown.look(1, ANA), "enter");
}

#[gpui::test]
fn test_a_click_before_the_entries_are_read_finds_the_player_already_in(cx: &mut TestAppContext) {
    let world = World::both();
    // entered on the TCG+ site; not read yet since the app started
    let entered = ("bnid-2".to_owned(), BTreeSet::from([1]));
    world.api.with(|state| state.entries.extend([entered]));
    let mut shown = Shown::new(world, cx);
    assert_eq!(shown.look(1, ANA), "enter");
    shown.click("entry-1-2");
    assert_eq!(shown.world.calls(), []);
    let told = shown.told();
    assert!(
        matches!(told.as_slice(), [(Kind::Done, text)] if text.starts_with("ana is already registered at Dragon Cards")),
        "{told:?}"
    );
    assert_eq!(shown.look(1, ANA), "entered");
}

#[gpui::test]
fn test_entries_read_from_tcg_plus_show_per_player(cx: &mut TestAppContext) {
    let world = World::both();
    let entered = ("bnid-1".to_owned(), BTreeSet::from([2]));
    world.api.with(|state| state.entries.extend([entered]));
    world.entries.refresh(None);
    let mut shown = Shown::new(world, cx);
    let looks = [(1, RAN), (2, RAN), (1, ANA), (2, ANA)];
    let looks = looks.map(|(event, player)| shown.look(event, player));
    assert_eq!(looks, ["enter", "entered", "enter", "enter"]);
    let ids = |ids: &[i64]| ids.iter().copied().collect::<BTreeSet<i64>>();
    shown.tab.read_with(shown.cx, |tab, cx| {
        let entries = tab.entries.read(cx);
        let handles: Vec<_> = entries.players().iter().map(|p| p.handle()).collect();
        assert_eq!(handles, ["ran", "ana"]);
        assert!(entries.entered_by(2, &ids(&[ANA, RAN])));
        assert!(!entries.entered_by(2, &ids(&[ANA])) && !entries.entered_by(1, &ids(&[RAN])));
    });
}

#[gpui::test]
fn test_a_questionnaire_the_app_cant_show_opens_the_event_on_tcg_plus(cx: &mut TestAppContext) {
    let world = World::both();
    let played = Question::new(11, QuestionKind::Single, "Played before?")
        .required()
        .with_options(["Yes", "No"]);
    let asks = Questionnaire {
        unsupported: true,
        ..Questionnaire::new(vec![played], "")
    };
    let conditions = EntryConditions {
        questionnaire: asks,
        ..EntryConditions::default()
    };
    world
        .api
        .with(|state| state.conditions_for.insert(1, conditions));
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-1");
    let message = shown.message();
    assert!(
        message.contains("a questionnaire the app can't show"),
        "{message}"
    );
    let opened = shown.cx.opened_url();
    assert_eq!(
        opened.as_deref(),
        Some("https://www.bandai-tcg-plus.com/event/1")
    );
    assert_eq!(shown.world.calls(), []);
    assert_eq!(shown.look(1, RAN), "enter");
}

#[gpui::test]
fn test_registered_chip_reads_registered(cx: &mut TestAppContext) {
    let mut shown = Shown::new(World::both(), cx);
    shown.click("entry-1-1");
    let (ran, ana) = (shown.chip(1, RAN), shown.chip(1, ANA));
    let worn = |chip: &serde_json::Value| json!([chip["text"], chip["icon"], chip["tone"]]);
    // what each tone looks like is in `controls::status_chip`
    assert_eq!(worn(&ran), json!(["ran registered", "CheckCircle", "Done"]));
    assert_eq!(worn(&ana), json!(["ana", "PersonAddAlt1", "Offer"]));
}

#[gpui::test]
fn test_unknown_entry_looks_unregistered(cx: &mut TestAppContext) {
    let world = World::both();
    assert_eq!(world.entries.entered(RAN, 1), None, "not read yet");
    let mut shown = Shown::new(world, cx);
    let chip = shown.chip(1, RAN);
    assert_eq!(
        json!([chip["text"], chip["icon"], chip["look"]]),
        json!(["ran", "PersonAddAlt1", "enter"])
    );
}
