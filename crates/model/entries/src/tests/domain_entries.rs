/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.056417
+ Revised: 	2026/12/16 04:26:14.518521
*/

//! When the app may try to enter a store event on TCG+, and what each outcome means.

use crate::{
    Answer, EntryConditions, EntryOutcome, Question, QuestionKind, Questionnaire, answered,
    entry_blocker, missing_answers,
};
use bounty_board_core::text::strip;
use jiff::{SignedDuration, Timestamp};
use proptest::prelude::*;

fn now() -> Timestamp {
    "2026-10-08T12:00:00Z".parse().expect("an instant")
}

fn later(by: SignedDuration) -> Timestamp {
    now().checked_add(by).expect("in range")
}

fn played() -> Question {
    Question::new(1, QuestionKind::Single, "Have you played before?")
        .required()
        .with_options(["Yes", "No"])
}

fn comment() -> Question {
    Question::new(2, QuestionKind::Text, "Anything to add?")
}

fn age() -> Question {
    Question::new(3, QuestionKind::Number, "Age").required()
}

fn decks() -> Question {
    Question::new(4, QuestionKind::Multiple, "Decks you play")
        .required()
        .with_options(["Red", "Blue", "Green"])
}

fn questions() -> Vec<Question> {
    vec![played(), comment(), age(), decks()]
}

fn outcome_of(conditions: &EntryConditions, at: Timestamp) -> Option<EntryOutcome> {
    entry_blocker(conditions, at).map(|result| result.outcome)
}

#[test]
fn test_an_open_event_with_nothing_special_can_be_tried() {
    let opened = EntryConditions::opening(later(SignedDuration::from_hours(-24)));
    assert_eq!(entry_blocker(&opened, now()), None);
    assert_eq!(entry_blocker(&EntryConditions::default(), now()), None);
}

#[test]
fn test_each_blocker_says_why() {
    let with = |change: fn(&mut EntryConditions)| {
        let mut conditions = EntryConditions::default();
        change(&mut conditions);
        conditions
    };
    let cases = [
        (
            with(|c| c.event_cancelled = true),
            EntryOutcome::EventCancelled,
        ),
        (with(|c| c.at_store = true), EntryOutcome::AtStore),
        (with(|c| c.team = true), EntryOutcome::NeedsSite),
        (with(|c| c.identity_check = true), EntryOutcome::NeedsSite),
        (
            with(|c| c.questionnaire = Questionnaire::unsupported(Vec::new())),
            EntryOutcome::NeedsSite,
        ),
        (
            EntryConditions::opening(later(SignedDuration::from_mins(1))),
            EntryOutcome::NotOpen,
        ),
        (with(|c| c.appliable = false), EntryOutcome::Closed),
    ];
    for (conditions, outcome) in cases {
        assert_eq!(
            outcome_of(&conditions, now()),
            Some(outcome),
            "{conditions:?}"
        );
    }
}

#[test]
fn test_a_cancelled_event_wins_over_every_other_reason() {
    let everything = EntryConditions {
        event_cancelled: true,
        at_store: true,
        team: true,
        appliable: false,
        ..EntryConditions::opening(later(SignedDuration::from_hours(24)))
    };
    assert_eq!(
        outcome_of(&everything, now()),
        Some(EntryOutcome::EventCancelled)
    );
}

#[test]
fn test_the_store_taking_entries_itself_wins_over_site_steps() {
    let conditions = EntryConditions {
        at_store: true,
        questionnaire: Questionnaire::unsupported(Vec::new()),
        ..EntryConditions::default()
    };
    assert_eq!(outcome_of(&conditions, now()), Some(EntryOutcome::AtStore));
}

#[test]
fn test_a_questionnaire_the_app_can_show_doesnt_block() {
    let conditions = EntryConditions {
        questionnaire: Questionnaire::new(questions(), "Thanks"),
        ..EntryConditions::default()
    };
    assert_eq!(entry_blocker(&conditions, now()), None);
}

#[test]
fn test_not_open_yet_is_told_apart_from_closed() {
    let conditions = EntryConditions {
        appliable: false,
        ..EntryConditions::opening(later(SignedDuration::from_hours(2)))
    };
    assert_eq!(outcome_of(&conditions, now()), Some(EntryOutcome::NotOpen));
    assert_eq!(
        outcome_of(&conditions, later(SignedDuration::from_hours(3))),
        Some(EntryOutcome::Closed)
    );
}

#[test]
fn test_the_opening_moment_itself_counts_as_open() {
    assert_eq!(entry_blocker(&EntryConditions::opening(now()), now()), None);
}

#[test]
fn test_only_registered_waitlisted_and_already_entered_mean_entered() {
    let entered = [
        EntryOutcome::Registered,
        EntryOutcome::Waitlisted,
        EntryOutcome::AlreadyEntered,
    ];
    for outcome in EntryOutcome::ALL {
        assert_eq!(outcome.entered(), entered.contains(&outcome), "{outcome:?}");
    }
}

#[test]
fn test_every_required_question_unanswered_is_missing_in_order() {
    let questions = questions();
    assert_eq!(
        missing_answers(&questions, &[]),
        [&played(), &age(), &decks()]
    );
}

#[test]
fn test_an_optional_question_left_blank_is_not_missing() {
    let given = [
        Answer::new(played(), ["No"]),
        Answer::new(age(), ["17"]),
        Answer::new(decks(), ["Blue"]),
    ];
    assert!(missing_answers(&questions(), &given).is_empty());
}

#[test]
fn test_an_answer_counts_only_when_usable_for_its_question() {
    let cases = [
        (Answer::new(comment(), ["  "]), false),
        (Answer::new(comment(), ["Hi\nthere"]), true),
        (Answer::new(played(), Vec::<String>::new()), false),
        (Answer::new(played(), ["Maybe"]), false),
        (Answer::new(played(), ["Yes", "No"]), false),
        (Answer::new(played(), ["Yes"]), true),
        (Answer::new(age(), ["seventeen"]), false),
        (Answer::new(age(), ["-1.5"]), true),
        (Answer::new(age(), ["17"]), true),
        (Answer::new(decks(), ["Blue", "Red"]), true),
        (Answer::new(decks(), ["Blue", "Purple"]), false),
    ];
    for (answer, usable) in cases {
        assert_eq!(answered(&answer), usable, "{answer:?}");
    }
}

#[test]
fn test_an_unusable_answer_leaves_its_question_missing() {
    let only = [played()];
    assert_eq!(
        missing_answers(&only, &[Answer::new(played(), ["Maybe"])]),
        [&played()]
    );
}

/// A usable answer to each question, in order.
fn usable_answers() -> impl Strategy<Value = Vec<Answer>> {
    let one = proptest::sample::select(vec!["Yes", "No"]);
    // unique options in any order (Python's `st.lists(unique=True)`)
    let several = proptest::sample::subsequence(vec!["Red", "Blue", "Green"], 1..=3).prop_shuffle();
    // any integer, as `str(n)` writes it (Python's `st.integers()` has no bounds)
    let number = "0|-?[1-9][0-9]{0,40}";
    // any characters but not blank once stripped (Python's `st.text(min_size=1).filter(str.strip)`)
    let text = proptest::collection::vec(any::<char>(), 1..12)
        .prop_map(String::from_iter)
        .prop_filter("not blank", |t| !strip(t).is_empty());
    (one, text, number, several).prop_map(|(one, text, number, several)| {
        vec![
            Answer::new(played(), [one]),
            Answer::new(comment(), [text]),
            Answer::new(age(), [number]),
            Answer::new(decks(), several),
        ]
    })
}

proptest! {
    #[test]
    fn property_answers_covering_every_required_question_leave_none_missing(
        answers in usable_answers(),
        skip_comment in any::<bool>(),
    ) {
        let kept: Vec<Answer> = answers
            .into_iter()
            .filter(|a| !(skip_comment && a.question.id == comment().id))
            .collect();
        prop_assert!(missing_answers(&questions(), &kept).is_empty());
    }
}
