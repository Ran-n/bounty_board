/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:29.076066
+ Revised: 	2026/12/20 15:29:29.076066
*/

//! What the questionnaire tests share: the four kinds of question, and a card with them open.

use super::{
    made_up::{RAN, World},
    shown::Shown,
};
use bounty_board_entries::{
    Answer, EntryConditions, Question, QuestionKind, Questionnaire, testing::TcgPlusState,
};
use gpui::TestAppContext;
use serde_json::Value;

pub fn played() -> Question {
    Question::new(11, QuestionKind::Single, "Played before?")
        .required()
        .with_options(["Yes", "No"])
}

pub fn comment() -> Question {
    Question::new(12, QuestionKind::Text, "Anything to add?")
}

pub fn age() -> Question {
    Question::new(13, QuestionKind::Number, "Age")
}

pub fn decks() -> Question {
    Question::new(14, QuestionKind::Multiple, "Decks")
        .required()
        .with_options(["Red", "Blue", "Green"])
}

/// The four kinds of question, the first and the last required.
pub fn all_kinds() -> Questionnaire {
    let questions = vec![played(), comment(), age(), decks()];
    Questionnaire::new(questions, "Thanks for applying.")
}

/// The event asks this before anyone is entered.
pub fn ask(world: &World, event_id: i64, questionnaire: Questionnaire) {
    let conditions = EntryConditions {
        questionnaire,
        ..EntryConditions::default()
    };
    world
        .api
        .with(|state| state.conditions_for.insert(event_id, conditions));
}

/// The questionnaire of event 1 open for ran.
pub fn opened(questionnaire: Questionnaire, cx: &mut TestAppContext) -> Shown<'_> {
    let world = World::both();
    ask(&world, 1, questionnaire);
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-1");
    let row = shown.entry(1);
    assert_eq!(row["asks"], "ran", "{row}");
    assert!(shown.chip_of(2, RAN).is_some(), "the other event's row");
    shown
}

/// The questionnaire of event 1.
impl Shown<'_> {
    /// Which question is shown, counted from 1.
    pub fn step(&mut self) -> i64 {
        self.entry(1)["step"].as_i64().expect("a step")
    }

    pub fn values(&mut self) -> Value {
        self.entry(1)["values"].clone()
    }

    pub fn ready(&mut self) -> bool {
        self.entry(1)["ready"] == true
    }

    /// The answers sent.
    pub fn sent(&self) -> Vec<Answer> {
        let sent = |state: &mut TcgPlusState| state.answers_for.get(&1).cloned();
        self.world.api.with(sent).expect("answers sent")
    }

    pub fn next(&mut self) {
        self.press("entry-1-next");
    }

    pub fn previous(&mut self) {
        self.press("entry-1-previous");
    }

    /// Answers "Played before?" with No (which moves on), goes Next past "Anything to add?" and "Age", and ticks Blue
    /// then Red on "Decks".
    pub fn answer_required(&mut self) {
        self.press("entry-1-option-1");
        self.next();
        self.next();
        self.press("entry-1-option-1");
        self.press("entry-1-option-0");
        assert_eq!((self.step(), self.ready()), (4, true));
    }
}
