/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:28.345608
+ Revised: 	2026/12/20 15:29:28.345608
*/

//! Arming a player's chip on a store event whose registration hasn't opened.

use super::{
    made_up::{RAN, World, hobby_port, hours_from_start},
    shown::Shown,
};
use crate::messages::Kind;
use bounty_board_core::testing::start;
use bounty_board_entries::{EntryConditions, Question, QuestionKind, Questionnaire};
use bounty_board_i18n::format_date;
use bounty_board_stores::{StoreEvent, testing::store_event};
use gpui::TestAppContext;
use jiff::tz::TimeZone;
use serde_json::json;
use std::{collections::BTreeSet, sync::Arc};

/// Event 1 opens for registration in an hour; event 2 opened already. "ran" is signed in to TCG+.
pub fn opening() -> World {
    let world = World::new(&[RAN]);
    let opens = hours_from_start(1);
    world.list(vec![
        StoreEvent {
            registration_opens_at: Some(opens),
            ..store_event(1)
        },
        StoreEvent {
            registration_opens_at: Some(start()),
            ..hobby_port()
        },
    ]);
    asks(&world, EntryConditions::opening(opens));
    world
}

/// What TCG+ asks for event 1.
fn asks(world: &World, conditions: EntryConditions) {
    world
        .api
        .with(|state| state.conditions_for.insert(1, conditions));
}

/// When event 1 opens, as the chip writes it on this PC's clock.
fn when() -> String {
    let opens = hours_from_start(1).to_zoned_datetime(TimeZone::system());
    format_date(opens.datetime(), "weekday_day_month_time").expect("a moment with its time")
}

#[gpui::test]
fn test_before_the_opening_the_chip_is_an_alarm(cx: &mut TestAppContext) {
    let mut shown = Shown::new(opening(), cx);
    let chip = shown.chip(1, RAN);
    assert_eq!(
        json!([chip["text"], chip["icon"], chip["look"]]),
        json!(["ran", "Alarm", "arm"])
    );
    let hint = format!("Enter ran the moment registration opens ({})", when());
    assert_eq!(chip["hint"], hint);
    let open = shown.chip(2, RAN);
    assert_eq!(open["icon"], "PersonAddAlt1", "already open: enters now");
}

#[gpui::test]
fn test_a_click_arms_and_one_more_disarms_in_place(cx: &mut TestAppContext) {
    let mut shown = Shown::new(opening(), cx);
    shown.click("entry-1-1");
    let chip = shown.chip(1, RAN);
    assert_eq!(
        json!([chip["text"], chip["icon"], chip["look"]]),
        json!([format!("ran · {}", when()), "AlarmOn", "armed"])
    );
    let hint = format!("Armed: ran is entered at {}. Click to disarm.", when());
    assert_eq!(chip["hint"], hint);
    assert_eq!(shown.world.auto.armed(1), BTreeSet::from([RAN]));
    assert_eq!(shown.world.calls(), [], "nothing entered yet");
    shown.click("entry-1-1");
    assert_eq!(shown.chip(1, RAN)["text"], "ran");
    assert!(shown.world.auto.armed(1).is_empty());
    let told = shown.told();
    assert_eq!(told, [], "no confirm step, no message: the chip says it");
}

#[gpui::test]
fn test_an_event_asking_questions_is_refused_with_the_reason(cx: &mut TestAppContext) {
    let world = opening();
    let deck = Question::new(1, QuestionKind::Text, "Deck?").required();
    let conditions = EntryConditions {
        questionnaire: Questionnaire::new(vec![deck], ""),
        ..EntryConditions::opening(hours_from_start(1))
    };
    asks(&world, conditions);
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-1");
    let told = shown.told().pop().expect("a message");
    assert!(
        told.0 == Kind::Failure && told.1.contains("register ran by hand when it opens"),
        "{told:?}"
    );
    assert_eq!(shown.chip(1, RAN)["text"], "ran");
    assert!(shown.world.auto.armed(1).is_empty());
}

#[gpui::test]
fn test_an_entered_player_keeps_the_green_chip(cx: &mut TestAppContext) {
    let world = opening();
    let entered = ("bnid-1".to_owned(), BTreeSet::from([1]));
    world.api.with(|state| state.entries.extend([entered]));
    world.entries.refresh(None);
    let mut shown = Shown::new(world, cx);
    let chip = shown.chip(1, RAN);
    assert_eq!(
        json!([chip["text"], chip["icon"]]),
        json!(["ran registered", "CheckCircle"])
    );
}

/// The chips read the arms from memory: neither a click nor drawing them may touch the database on the window's thread.
#[gpui::test]
fn test_arming_needs_no_database_on_the_event_loop(cx: &mut TestAppContext) {
    let mut shown = Shown::new(opening(), cx);
    let window = std::thread::current().id();
    shown.world.uow.on_begin(Some(Arc::new(move || {
        assert_ne!(std::thread::current().id(), window, "the window waits");
    })));
    shown.click("entry-1-1");
    let chip = shown.chip(1, RAN);
    let text = chip["text"].as_str().expect("its text");
    assert!(text.starts_with("ran · "), "{text}");
    shown.world.uow.on_begin(None);
}

/// Registration opened sooner than listed: the click enters the player instead, as TCG+ says it may.
#[gpui::test]
fn unit_arming_an_event_open_already_enters_the_player(cx: &mut TestAppContext) {
    let world = opening();
    asks(&world, EntryConditions::opening(start()));
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-1");
    assert_eq!(shown.look(1, RAN), "entered");
    let message = shown.message();
    assert!(message.starts_with("ran is registered at"), "{message}");
}

/// The chip waits while the event is read from TCG+, and a second click does not disarm what is being armed.
#[gpui::test]
fn unit_a_second_click_while_arming_goes_unheard(cx: &mut TestAppContext) {
    let world = opening();
    let go = world.hold();
    let mut shown = Shown::new(world, cx);
    shown.press("entry-1-1");
    assert_eq!(shown.chip(1, RAN)["busy"], true);
    shown.press("entry-1-1");
    go.set();
    shown.settle();
    assert_eq!(shown.look(1, RAN), "armed");
}
