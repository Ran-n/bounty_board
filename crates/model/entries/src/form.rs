/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:12.758955
+ Revised: 	2026/12/20 15:29:12.758955
*/

//! A questionnaire being answered for one player's entry (`Form` and `number_error` of the Python
//! `ui/views/entry_questionnaire.py`): one question shown at a time. The answers belong to that one entry and are
//! never saved.

use crate::questionnaire::{
    Answer, Question, QuestionKind, Questionnaire, answered, missing_answers,
};
use bounty_board_core::enlarged::{Moved, Turn};
use bounty_board_core::text::strip;
use bounty_board_i18n::Translator;
use std::collections::BTreeMap;

/// The answers given so far, and which question is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    questionnaire: Questionnaire,
    /// Per question ID, what was given (the ticked options in the order ticked, for several).
    values: BTreeMap<i64, Vec<String>>,
    step: usize,
}

impl Form {
    /// Nothing answered, the first question shown.
    pub fn new(questionnaire: Questionnaire) -> Self {
        Self {
            questionnaire,
            values: BTreeMap::new(),
            step: 0,
        }
    }

    pub fn questionnaire(&self) -> &Questionnaire {
        &self.questionnaire
    }

    /// The question shown; `None` in a questionnaire that asks nothing.
    pub fn question(&self) -> Option<&Question> {
        self.questionnaire.questions.get(self.step)
    }

    /// Which question is shown, counted from 1, and how many there are.
    pub fn place(&self) -> (usize, usize) {
        (self.step + 1, self.questionnaire.questions.len())
    }

    pub fn at_first(&self) -> bool {
        self.step == 0
    }

    pub fn at_last(&self) -> bool {
        self.step + 1 >= self.questionnaire.questions.len()
    }

    /// Show the question before or after, if there is one.
    pub fn go(&mut self, turn: Turn) -> Moved {
        let stays = match turn {
            Turn::Previous => self.at_first(),
            Turn::Next => self.at_last(),
        };
        if stays {
            return Moved::No;
        }
        match turn {
            Turn::Previous => self.step -= 1,
            Turn::Next => self.step += 1,
        }
        Moved::Yes
    }

    /// What was given to the question so far.
    pub fn values(&self, question_id: i64) -> &[String] {
        self.values.get(&question_id).map_or(&[], Vec::as_slice)
    }

    /// The one value of a text, a number or a single choice; an empty one is no answer.
    pub fn set(&mut self, question_id: i64, value: &str) {
        let given = (!value.is_empty()).then(|| value.to_owned());
        self.values.insert(question_id, given.into_iter().collect());
    }

    /// Tick the option of a question that takes several, or take its tick away.
    pub fn tick(&mut self, question_id: i64, option: &str) {
        let ticked = self.values.entry(question_id).or_default();
        let count = ticked.len();
        ticked.retain(|other| other != option);
        if ticked.len() == count {
            ticked.push(option.to_owned());
        }
    }

    /// What was given, blank answers left out (an optional question left blank is not answered).
    pub fn answers(&self) -> Vec<Answer> {
        let given = |question: &Question| {
            let values = self.values(question.id);
            let said = values.iter().any(|value| !strip(value).is_empty());
            said.then(|| Answer::new(question.clone(), values.to_vec()))
        };
        self.questionnaire
            .questions
            .iter()
            .filter_map(given)
            .collect()
    }

    /// Every required question answered, and every answer given a usable one: an optional number question holding
    /// text would otherwise be dropped on the way to TCG+.
    pub fn is_ready(&self) -> bool {
        let given = self.answers();
        missing_answers(&self.questionnaire.questions, &given).is_empty()
            && given.iter().all(answered)
    }

    /// What is wrong with the number being typed, in `tr`'s language; nothing under any other kind of question.
    pub fn error_in(&self, tr: &Translator) -> Option<String> {
        let question = self.question()?;
        let value = self.values(question.id).first()?;
        number_error_in(tr, question, value)
    }
}

/// "Enter a number" while `value` is something else in a number question; nothing while blank.
pub fn number_error_in(tr: &Translator, question: &Question, value: &str) -> Option<String> {
    let usable = question.kind != QuestionKind::Number
        || strip(value).is_empty()
        || answered(&Answer::new(question.clone(), [value]));
    (!usable).then(|| tr.t("entry.questionnaire_number", &[]))
}
