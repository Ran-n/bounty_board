/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:35.195702
+ Revised: 	2026/12/20 15:29:35.195702
*/

//! Register at the end of a questionnaire: when it works, what it sends, and what stays on screen.

use super::{
    asked::{age, all_kinds, ask, decks, opened, played},
    entering::call,
    made_up::RAN,
    shown::alone,
    tab::StoreCards,
};
use bounty_board_entries::{Answer, EntryOutcome, EntryResult, Question, QuestionKind};
use bounty_board_settings::SettingsRepository;
use gpui::TestAppContext;
use serde_json::{Value, json};
use std::rc::Rc;

#[gpui::test]
fn test_register_stays_dimmed_until_every_required_question_is_answered(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    assert!(!shown.ready());
    shown.press("entry-1-option-0");
    assert!(!shown.ready());
    shown.click("entry-1-register");
    assert_eq!(shown.world.calls(), [], "dimmed");
    shown.next();
    shown.next();
    shown.press("entry-1-option-1");
    shown.press("entry-1-option-0");
    assert!(shown.ready());
}

#[gpui::test]
fn test_register_works_from_any_step(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.answer_required();
    for _ in 0..3 {
        shown.previous();
    }
    assert_eq!((shown.step(), shown.ready()), (1, true));
    shown.click("entry-1-register");
    let expected = [
        Answer::new(played(), ["No"]),
        Answer::new(decks(), ["Blue", "Red"]),
    ];
    assert_eq!(shown.sent(), expected);
}

#[gpui::test]
fn test_registering_sends_the_answers_and_shows_the_player_in(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.press("entry-1-option-1");
    shown.next();
    shown.type_answer("17");
    shown.next();
    shown.press("entry-1-option-1");
    shown.press("entry-1-option-0");
    shown.click("entry-1-register");
    let expected = [
        Answer::new(played(), ["No"]),
        Answer::new(age(), ["17"]),
        Answer::new(decks(), ["Blue", "Red"]),
    ];
    assert_eq!(shown.sent(), expected);
    let message = shown.message();
    assert!(
        message.starts_with("ran is registered at Dragon Cards"),
        "{message}"
    );
    assert_eq!(shown.look(1, RAN), "entered");
    assert!(!shown.has("entry-1-option-0"));
}

#[gpui::test]
fn test_navigation_is_disabled_while_registering(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.answer_required();
    shown.previous();
    let go = shown.world.hold();
    shown.press("entry-1-register");
    assert_eq!(shown.entry(1)["busy"], true);
    for button in ["previous", "next", "back", "register"] {
        shown.press(&format!("entry-1-{button}"));
        assert_eq!(shown.step(), 3, "{button}");
    }
    shown.press("entry-1-answer");
    shown.cx.simulate_input("9");
    assert_eq!(shown.values(), json!([]), "the field takes no letters");
    go.set();
    shown.settle();
    assert_eq!(shown.look(1, RAN), "entered");
    assert_eq!(shown.world.calls(), [call("register", "Ran", 1)]);
}

/// Text typed into an optional number question used to pass the form, then was dropped without a word on the way to
/// TCG+.
#[gpui::test]
fn regression_text_in_an_optional_number_question_keeps_register_dimmed(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.answer_required();
    shown.previous();
    shown.type_answer("seventeen");
    assert_eq!(shown.entry(1)["error"], "Enter a number");
    assert!(!shown.ready());
    shown.type_answer("17");
    assert_eq!(shown.entry(1)["error"], Value::Null);
    assert!(shown.ready());
}

#[gpui::test]
fn test_blank_optional_answers_are_not_sent(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.press("entry-1-option-1");
    shown.type_answer("   ");
    assert_eq!(shown.entry(1)["error"], Value::Null);
    shown.next();
    shown.next();
    shown.press("entry-1-option-1");
    shown.press("entry-1-option-0");
    assert!(shown.ready());
    shown.click("entry-1-register");
    let asked: Vec<i64> = shown.sent().iter().map(|a| a.question.id).collect();
    assert_eq!(asked, [played().id, decks().id]);
}

#[gpui::test]
fn test_back_brings_the_chips_back_and_drops_the_answers(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.answer_required();
    shown.click("entry-1-back");
    assert!(shown.chip_of(1, RAN).is_some() && shown.chip_of(2, RAN).is_some());
    assert!(!shown.has("entry-1-option-0"));
    shown.click("entry-1-1");
    assert_eq!((shown.step(), shown.ready()), (1, false), "a fresh form");
    assert_eq!(shown.values(), json!([]));
    assert_eq!(shown.world.calls(), []);
}

#[gpui::test]
fn test_answers_tcg_plus_refuses_stay_on_screen_to_fix(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    let refused = EntryResult::with_detail(EntryOutcome::Refused, "answer out of range");
    shown.world.api.with(|state| state.answer = refused);
    shown.answer_required();
    shown.click("entry-1-register");
    assert_eq!(shown.message(), "TCG+ refused ran: answer out of range");
    assert_eq!(shown.step(), 4, "on the step it was sent from");
    assert_eq!(shown.values(), json!(["Blue", "Red"]));
    assert!(shown.ready());
    for _ in 0..3 {
        shown.previous();
    }
    assert_eq!(shown.values(), json!(["No"]));
}

#[gpui::test]
fn test_a_questionnaire_changed_meanwhile_says_what_is_missing(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.answer_required();
    let mut newer = all_kinds();
    let leader = Question::new(15, QuestionKind::Text, "Leader?").required();
    newer.questions.push(leader);
    ask(&shown.world, 1, newer);
    shown.click("entry-1-register");
    assert_eq!(
        shown.message(),
        "Answer every question marked * to register ran."
    );
    assert_eq!(shown.world.calls(), []);
    assert_eq!(shown.values(), json!(["Blue", "Red"]), "still there");
}

#[gpui::test]
fn test_the_answers_are_not_kept_for_the_next_run(cx: &mut TestAppContext) {
    let mut shown = opened(all_kinds(), cx);
    shown.answer_required();
    let kept = format!("{:?}", shown.world.settings.current());
    assert!(!kept.contains("Blue"), "{kept}");
    let world = Rc::clone(&shown.world);
    shown.close();
    let (tab, cx) = alone(cx, |window, cx| StoreCards::new(&world, window, cx));
    let row = tab.read_with(cx, |tab, cx| tab.entry(1, cx));
    assert!(row["chips"].is_array(), "a new window starts over: {row}");
}
