/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:33.992904
+ Revised: 	2026/12/20 17:50:21.668337
*/

//! Going through a store event's questionnaire in its card, one question at a time.

use super::{
    asked::{age, all_kinds, ask, comment, opened, played},
    made_up::{RAN, World},
    shown::Shown,
};
use bounty_board_entries::{Answer, Questionnaire};
use gpui::TestAppContext;
use serde_json::json;

#[gpui::test]
fn test_a_questionnaire_opens_on_its_first_question(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    let expected = json!({
        "asks": "ran", "title": "TCG+ asks before entering ran:", "place": "Question 1 of 4",
        "asked": "Played before? *", "busy": false, "intro": "Thanks for applying.", "step": 1, "total": 4,
        "question": "Played before?", "required": true, "kind": "single", "options": ["Yes", "No"],
        "values": [], "ready": false, "error": null,
    });
    assert_eq!(shown.entry(1), expected);
    assert!(shown.has("entry-1-option-0") && shown.has("entry-1-option-1"));
    assert!(!shown.has("entry-1-option-2") && !shown.has("entry-1-answer"));
    shown.previous();
    assert_eq!(shown.step(), 1, "nothing before the first");
    assert!(shown.chip_of(1, RAN).is_none() && shown.chip_of(2, RAN).is_some());
    assert_eq!((shown.world.calls(), shown.told()), (vec![], vec![]));
}

#[gpui::test]
fn test_picking_a_choice_moves_to_the_next_question(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.press("entry-1-option-1");
    assert_eq!(shown.entry(1)["question"], "Anything to add?");
    assert_eq!(shown.step(), 2);
    shown.cx.simulate_input("Hi"); // the keyboard is in its field already
    assert_eq!(shown.values(), json!(["Hi"]));
    shown.previous();
    assert_eq!(shown.step(), 1, "there is a way back now");
}

#[gpui::test]
fn test_next_and_previous_keep_the_answers(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.press("entry-1-option-1");
    shown.type_answer("Bring sleeves");
    shown.next();
    shown.next();
    shown.press("entry-1-option-1");
    for _ in 0..3 {
        shown.previous();
    }
    assert_eq!((shown.step(), shown.values()), (1, json!(["No"])));
    shown.next();
    assert_eq!(shown.values(), json!(["Bring sleeves"]));
    shown.press_key("end");
    shown.cx.simulate_input("!"); // the field holds it too
    assert_eq!(shown.values(), json!(["Bring sleeves!"]));
    shown.next();
    shown.next();
    assert_eq!(shown.values(), json!(["Blue"]));
}

#[gpui::test]
fn test_changing_an_earlier_choice_moves_on_from_there(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.answer_required();
    for _ in 0..3 {
        shown.previous();
    }
    shown.press("entry-1-option-0");
    assert_eq!(shown.step(), 2);
    shown.click("entry-1-register");
    assert_eq!(shown.sent()[0], Answer::new(played(), ["Yes"]));
}

#[gpui::test]
fn test_enter_in_a_number_field_moves_on_only_with_a_number(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.press("entry-1-option-1");
    shown.next();
    shown.type_answer("seventeen");
    shown.press_key("enter");
    assert_eq!(shown.step(), 3);
    assert_eq!(shown.entry(1)["error"], "Enter a number");
    shown.type_answer("17");
    shown.press_key("enter");
    assert_eq!(shown.step(), 4);
    shown.previous();
    shown.type_answer("");
    assert_eq!(shown.values(), json!([]));
    shown.press_key("enter");
    assert_eq!(shown.step(), 4, "an optional question left blank moves on");
}

#[gpui::test]
fn test_a_text_field_does_not_move_on_with_enter(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.press("entry-1-option-1");
    shown.type_answer("Bring sleeves");
    shown.press_key("enter");
    assert_eq!(shown.step(), 2);
    assert_eq!(shown.values(), json!(["Bring sleeves"]));
}

#[gpui::test]
fn test_the_last_question_has_no_next(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.answer_required();
    shown.next();
    assert_eq!(shown.step(), 4);
    shown.press("entry-1-option-2");
    assert_eq!(shown.step(), 4);
    assert_eq!(shown.values(), json!(["Blue", "Red", "Green"]));
}

/// Flet's group could hand back "nothing picked"; here nothing can be unpicked, and a question passed by without a
/// pick has no answer.
#[gpui::test]
fn test_a_cleared_choice_stays_on_its_question(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.next();
    shown.previous();
    assert_eq!((shown.step(), shown.ready()), (1, false));
    assert_eq!(shown.values(), json!([]));
    shown.click("entry-1-register");
    assert_eq!(shown.world.calls(), [], "dimmed: a click does nothing");
}

#[gpui::test]
fn test_the_last_choice_question_stays_put_once_answered(cx: &mut TestAppContext) {
    let asks = Questionnaire::new(vec![comment(), played()], "");
    let mut shown = opened(asks, cx);
    shown.next();
    shown.press("entry-1-option-0");
    assert_eq!((shown.step(), shown.ready()), (2, true));
}

#[gpui::test]
fn test_a_single_question_has_no_navigation(cx: &mut TestAppContext) {
    let mut shown = opened(Questionnaire::new(vec![played()], ""), cx);
    assert_eq!(shown.entry(1)["place"], json!(null));
    for part in ["step", "previous", "next"] {
        assert!(!shown.has(&format!("entry-1-{part}")), "{part}");
    }
    shown.press("entry-1-option-1");
    assert_eq!((shown.values(), shown.ready()), (json!(["No"]), true));
}

/// The card was kept by what it showed; a key without the step handed back the one still showing the question before.
#[gpui::test]
fn regression_a_step_change_redraws_the_cached_card(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    assert!(shown.has("entry-1-option-0") && !shown.has("entry-1-answer"));
    shown.next();
    assert!(!shown.has("entry-1-option-0") && shown.has("entry-1-answer"));
}

/// Another event's questionnaire opens beside this one: each keeps its own field.
#[gpui::test]
fn unit_two_questionnaires_side_by_side_keep_their_own_answers(cx: &mut TestAppContext) {
    let world = World::both();
    for event in [1, 2] {
        ask(&world, event, Questionnaire::new(vec![age()], ""));
    }
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-1");
    shown.type_answer("17");
    shown.click("entry-2-2");
    shown.type_answer("18");
    assert_eq!(shown.values(), json!(["17"]));
    assert_eq!(shown.entry(2)["values"], json!(["18"]));
    shown.click("entry-1-back");
    assert!(shown.has("entry-2-answer") && !shown.has("entry-1-answer"));
    shown.press("entry-2-answer");
    shown.type_answer("19");
    assert_eq!(shown.entry(2)["values"], json!(["19"]));
}
