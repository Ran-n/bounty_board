/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:13.642383
+ Revised: 	2026/12/20 15:29:13.642383
*/

//! A questionnaire being answered: the question shown, what is given and what may be sent.

use crate::{Answer, Form, Question, QuestionKind, Questionnaire};
use bounty_board_core::enlarged::{Moved, Turn};
use bounty_board_i18n::Translator;

const NOTHING: [String; 0] = [];

fn played() -> Question {
    Question::new(11, QuestionKind::Single, "Played before?")
        .required()
        .with_options(["Yes", "No"])
}

fn comment() -> Question {
    Question::new(12, QuestionKind::Text, "Anything to add?")
}

fn age() -> Question {
    Question::new(13, QuestionKind::Number, "Age")
}

fn decks() -> Question {
    Question::new(14, QuestionKind::Multiple, "Decks")
        .required()
        .with_options(["Red", "Blue", "Green"])
}

fn form() -> Form {
    let questions = vec![played(), comment(), age(), decks()];
    Form::new(Questionnaire::new(questions, "Thanks for applying."))
}

#[test]
fn unit_one_question_shows_at_a_time_and_never_past_the_ends() {
    let mut form = form();
    assert_eq!(form.questionnaire().intro, "Thanks for applying.");
    assert_eq!((form.place(), form.question()), ((1, 4), Some(&played())));
    assert!(form.at_first() && !form.at_last());
    assert_eq!(form.go(Turn::Previous), Moved::No);
    for _ in 0..3 {
        assert_eq!(form.go(Turn::Next), Moved::Yes);
    }
    assert_eq!((form.place(), form.question()), ((4, 4), Some(&decks())));
    assert!(form.at_last() && !form.at_first());
    assert_eq!(form.go(Turn::Next), Moved::No);
    assert_eq!(form.go(Turn::Previous), Moved::Yes);
    assert_eq!(form.question(), Some(&age()));
}

#[test]
fn unit_a_questionnaire_without_questions_shows_none_and_is_ready() {
    let form = Form::new(Questionnaire::default());
    assert_eq!(form.question(), None);
    assert!(form.at_first() && form.at_last() && form.is_ready());
    assert_eq!(form.error_in(&Translator::bundled()), None);
}

#[test]
fn unit_the_answers_are_kept_as_ticked_and_blank_ones_left_out() {
    let mut form = form();
    form.set(11, "No");
    form.set(12, "   ");
    for option in ["Blue", "Green", "Red", "Green"] {
        form.tick(14, option);
    }
    assert_eq!(form.values(14), ["Blue", "Red"]);
    assert_eq!(form.values(99), NOTHING);
    assert_eq!(
        form.answers(),
        [
            Answer::new(played(), ["No"]),
            Answer::new(decks(), ["Blue", "Red"])
        ]
    );
    form.set(11, "");
    assert!(!form.is_ready(), "taken back");
}

#[test]
fn unit_it_may_be_sent_once_every_required_question_is_answered() {
    let mut form = form();
    assert!(!form.is_ready());
    form.set(11, "Yes");
    assert!(!form.is_ready());
    form.tick(14, "Blue");
    assert!(form.is_ready());
    form.tick(14, "Blue");
    assert!(!form.is_ready());
}

/// Text typed into an optional number question used to pass the form, then was dropped without a word on the way to
/// TCG+.
#[test]
fn unit_text_in_an_optional_number_question_is_an_error() {
    let tr = Translator::bundled();
    tr.choose("en");
    let mut form = form();
    form.set(11, "Yes");
    form.tick(14, "Blue");
    form.go(Turn::Next);
    form.set(12, "not a number, and it needn't be");
    assert_eq!(form.error_in(&tr), None);
    form.go(Turn::Next);
    assert_eq!(form.error_in(&tr), None, "nothing typed yet");
    form.set(13, "seventeen");
    assert_eq!(form.error_in(&tr).as_deref(), Some("Enter a number"));
    assert!(!form.is_ready());
    for fine in ["17", " 17.5 ", "  "] {
        form.set(13, fine);
        assert_eq!(form.error_in(&tr), None, "{fine:?}");
        assert!(form.is_ready(), "{fine:?}");
    }
}
