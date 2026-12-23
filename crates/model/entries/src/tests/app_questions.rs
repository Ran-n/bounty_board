/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.832460
+ Revised: 	2026/12/16 03:56:13.173110
*/

//! Entering an event that asks questions first: they are handed back unsent, and the answers go with the entry,
//! checked against the questions as TCG+ asks them now.

use super::world::Wired;
use crate::{
    Answer, Entering, EntryConditions, EntryOutcome, EntryResult, Question, QuestionKind,
    Questionnaire,
};
use bounty_board_core::log_capture::logs_at;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn played() -> Question {
    Question::new(11, QuestionKind::Single, "Played before?")
        .required()
        .with_options(["Yes", "No"])
}

fn comment() -> Question {
    Question::new(12, QuestionKind::Text, "Anything to add?")
}

fn asks() -> Questionnaire {
    Questionnaire::new(vec![played(), comment()], "Thanks for applying.")
}

fn entries_of(account: &str, events: &[i64]) -> BTreeMap<String, BTreeSet<i64>> {
    BTreeMap::from([(account.to_owned(), events.iter().copied().collect())])
}

pub(super) fn asking(questionnaire: Questionnaire) -> EntryConditions {
    EntryConditions {
        questionnaire,
        ..EntryConditions::default()
    }
}

#[test]
fn test_entering_an_event_without_questions_registers_at_once() {
    let w = Wired::signed_in();
    let found = w.entries.enter(w.ran, 5).unwrap();
    assert_eq!(
        found,
        Entering::Done(EntryResult::new(EntryOutcome::Registered))
    );
    assert_eq!(
        w.api.with(|s| s.answers_for.clone()),
        BTreeMap::from([(5, Vec::new())])
    );
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_entering_an_event_with_questions_hands_them_back_unsent() {
    let w = Wired::signed_in();
    w.api
        .with(|s| s.conditions_for = BTreeMap::from([(5, asking(asks()))]));
    assert_eq!(w.entries.enter(w.ran, 5).unwrap(), Entering::Asks(asks()));
    assert!(w.calls().is_empty());
    assert_eq!(w.entries.entered(w.ran, 5), Some(false));
}

#[test]
fn test_entering_a_blocked_event_says_why_before_any_question() {
    let unsupported = Questionnaire {
        unsupported: true,
        ..Questionnaire::new(vec![played()], "")
    };
    let cases = [
        (asking(unsupported), EntryOutcome::NeedsSite),
        (
            EntryConditions {
                appliable: false,
                ..asking(asks())
            },
            EntryOutcome::Closed,
        ),
    ];
    for (conditions, outcome) in cases {
        let w = Wired::signed_in();
        w.api
            .with(|s| s.conditions_for = BTreeMap::from([(5, conditions)]));
        assert_eq!(
            w.entries.enter(w.ran, 5).unwrap(),
            Entering::Done(EntryResult::new(outcome))
        );
    }
}

#[test]
fn test_entering_an_event_already_entered_asks_nothing() {
    let w = Wired::signed_in();
    w.api.with(|s| {
        s.entries = entries_of("bnid-1", &[5]);
        s.conditions_for = BTreeMap::from([(5, asking(asks()))]);
    });
    let found = w.entries.enter(w.ran, 5).unwrap();
    assert_eq!(
        found,
        Entering::Done(EntryResult::new(EntryOutcome::AlreadyEntered))
    );
}

#[test]
fn test_the_answers_go_with_the_entry() {
    let w = Wired::signed_in();
    w.api
        .with(|s| s.conditions_for = BTreeMap::from([(5, asking(asks()))]));
    let answers = [
        Answer::new(played(), ["No"]),
        Answer::new(comment(), ["First time!"]),
    ];
    assert_eq!(
        w.entries.register(w.ran, 5, &answers).unwrap().outcome,
        EntryOutcome::Registered
    );
    assert_eq!(w.api.with(|s| s.answers_for[&5].clone()), answers);
}

#[test]
fn test_a_required_question_unanswered_is_never_sent() {
    let cases = [
        Vec::new(),
        vec![Answer::new(comment(), ["hi"])],
        vec![Answer::new(played(), ["Maybe"])],
    ];
    for answers in cases {
        let w = Wired::signed_in();
        w.api
            .with(|s| s.conditions_for = BTreeMap::from([(5, asking(asks()))]));
        let found = w.entries.register(w.ran, 5, &answers).unwrap();
        assert_eq!(
            found,
            EntryResult::new(EntryOutcome::MissingAnswers),
            "{answers:?}"
        );
        assert!(w.calls().is_empty());
    }
}

#[test]
fn test_answers_to_a_questionnaire_that_changed_meanwhile_are_checked_again() {
    let w = Wired::signed_in();
    let asked_now = Question::new(13, QuestionKind::Single, "Played before?")
        .required()
        .with_options(["Yes", "No"]);
    let now = Questionnaire::new(vec![asked_now, comment()], "");
    w.api
        .with(|s| s.conditions_for = BTreeMap::from([(5, asking(now))]));
    let stale = [
        Answer::new(played(), ["Yes"]),
        Answer::new(comment(), ["hi"]),
    ];
    assert_eq!(
        w.entries.register(w.ran, 5, &stale).unwrap().outcome,
        EntryOutcome::MissingAnswers
    );
    assert!(w.calls().is_empty());
}

#[test]
fn test_answers_take_the_question_as_tcg_plus_words_it_now() {
    let w = Wired::signed_in();
    let reworded = Question::new(11, QuestionKind::Single, "Have you played before?")
        .required()
        .with_options(["Yes", "No"]);
    let now = Questionnaire::new(vec![reworded.clone()], "");
    w.api
        .with(|s| s.conditions_for = BTreeMap::from([(5, asking(now))]));
    let answers = [
        Answer::new(played(), ["Yes"]),
        Answer::new(comment(), ["dropped"]),
    ];
    w.entries.register(w.ran, 5, &answers).unwrap();
    assert_eq!(
        w.api.with(|s| s.answers_for[&5].clone()),
        [Answer::new(reworded, ["Yes"])]
    );
}

#[test]
fn test_a_renewed_session_still_sends_the_answers() {
    let w = Wired::signed_in();
    w.api.with(|s| {
        s.conditions_for = BTreeMap::from([(5, asking(asks()))]);
        s.valid = BTreeSet::from(["token-2".to_owned()]);
        s.renewals = BTreeMap::from([("token-1".to_owned(), "token-1b".to_owned())]);
    });
    let answers = [Answer::new(played(), ["Yes"])];
    assert_eq!(
        w.entries.register(w.ran, 5, &answers).unwrap().outcome,
        EntryOutcome::Registered
    );
    assert_eq!(w.api.with(|s| s.answers_for[&5].clone()), answers);
}

#[test]
fn test_the_answers_are_counted_in_the_log_never_written() {
    let w = Wired::signed_in();
    w.api
        .with(|s| s.conditions_for = BTreeMap::from([(5, asking(asks()))]));
    let answers = [
        Answer::new(played(), ["Yes"]),
        Answer::new(comment(), ["secret-ish"]),
    ];
    let (_, logged) = logs_at(tracing::Level::INFO, || {
        w.entries.register(w.ran, 5, &answers).unwrap()
    });
    assert!(
        logged.contains("2 answer(s)") && !logged.contains("secret-ish"),
        "{logged}"
    );
}

/// Answers were checked against the question as the window showed it, then sent with the question as TCG+ asks
/// it now: a choice it no longer offers went out.
#[test]
fn regression_an_optional_answer_the_question_no_longer_offers_is_dropped() {
    let w = Wired::signed_in();
    let shown = Question::new(14, QuestionKind::Single, "T-shirt size?").with_options(["S", "M"]);
    let asked_now =
        Question::new(14, QuestionKind::Single, "T-shirt size?").with_options(["L", "XL"]);
    w.api.with(|s| {
        s.conditions_for = BTreeMap::from([(5, asking(Questionnaire::new(vec![asked_now], "")))])
    });
    let found = w
        .entries
        .register(w.ran, 5, &[Answer::new(shown, ["M"])])
        .unwrap();
    assert_eq!(found.outcome, EntryOutcome::Registered);
    assert!(w.api.with(|s| s.answers_for[&5].clone()).is_empty());
}
