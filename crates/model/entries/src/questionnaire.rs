/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.417697
+ Revised: 	2026/12/16 03:56:12.769746
*/

//! The questions some store events ask on TCG+ before entering (`Question`, `Answer`, `Questionnaire`,
//! `answered` and `missing_answers` of the Python `domain/store_entries.py`).

use bounty_board_core::text::{decimal_value, strip};
use std::collections::BTreeSet;

/// What kind of answer a question takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuestionKind {
    Text,
    Number,
    /// One of the options.
    Single,
    /// Any of the options.
    Multiple,
}

impl QuestionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Single => "single",
            Self::Multiple => "multiple",
        }
    }

    /// Whether the answer is chosen among the question's options.
    pub fn is_choice(self) -> bool {
        matches!(self, Self::Single | Self::Multiple)
    }
}

/// One question TCG+ asks before entering an event.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Question {
    pub id: i64,
    pub kind: QuestionKind,
    pub title: String,
    pub required: Required,
    /// The choices of a [`QuestionKind::Single`] or [`QuestionKind::Multiple`] question, as TCG+ words them.
    pub options: Vec<String>,
}

/// Whether a question must be answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Required {
    Yes,
    #[default]
    No,
}

impl From<bool> for Required {
    fn from(required: bool) -> Self {
        if required { Self::Yes } else { Self::No }
    }
}

impl Question {
    /// A question with no options that need not be answered.
    pub fn new(id: i64, kind: QuestionKind, title: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            title: title.into(),
            required: Required::No,
            options: Vec::new(),
        }
    }

    /// The same question, required.
    #[must_use]
    pub fn required(self) -> Self {
        Self {
            required: Required::Yes,
            ..self
        }
    }

    /// The same question with these options.
    #[must_use]
    pub fn with_options<S: Into<String>>(self, options: impl IntoIterator<Item = S>) -> Self {
        Self {
            options: options.into_iter().map(Into::into).collect(),
            ..self
        }
    }

    pub fn is_required(&self) -> bool {
        self.required == Required::Yes
    }
}

/// The answer to one question.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Answer {
    pub question: Question,
    /// One value for text, number and single choice; the ticked options, in the order ticked, for multiple.
    pub values: Vec<String>,
}

impl Answer {
    pub fn new<S: Into<String>>(question: Question, values: impl IntoIterator<Item = S>) -> Self {
        Self {
            question,
            values: values.into_iter().map(Into::into).collect(),
        }
    }
}

/// What TCG+ asks before entering an event; no questions when it asks nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Questionnaire {
    /// In TCG+'s order.
    pub questions: Vec<Question>,
    /// Shown above the questions.
    pub intro: String,
    /// It has a kind of question the app can't show, so the entry is left to the TCG+ site.
    pub unsupported: bool,
}

impl Questionnaire {
    pub fn new(questions: Vec<Question>, intro: impl Into<String>) -> Self {
        Self {
            questions,
            intro: intro.into(),
            unsupported: false,
        }
    }

    /// A questionnaire the app can't show (with whatever questions it could read).
    pub fn unsupported(questions: Vec<Question>) -> Self {
        Self {
            questions,
            intro: String::new(),
            unsupported: true,
        }
    }
}

/// A number answer: digits (of any script, as Python's `\d`), maybe signed, maybe with decimals: what a number
/// field on the TCG+ site takes (`-?\d+(\.\d+)?`).
pub fn is_number_answer(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| decimal_value(c).is_some());
    match unsigned.split_once('.') {
        Some((whole, decimals)) => digits(whole) && digits(decimals),
        None => digits(unsigned),
    }
}

/// Whether the answer is a usable one for its question: not blank, a number for a number question, and only the
/// question's own options for a choice.
pub fn answered(answer: &Answer) -> bool {
    let (question, values) = (&answer.question, &answer.values);
    if values.is_empty() || values.iter().any(|v| strip(v).is_empty()) {
        return false;
    }
    if question.kind == QuestionKind::Multiple {
        let offered: BTreeSet<&String> = question.options.iter().collect();
        return values.iter().all(|v| offered.contains(v));
    }
    let [value] = values.as_slice() else {
        return false;
    };
    match question.kind {
        QuestionKind::Single => question.options.contains(value),
        QuestionKind::Number => is_number_answer(strip(value)),
        QuestionKind::Text | QuestionKind::Multiple => true,
    }
}

/// The required questions without a usable answer, in order.
pub fn missing_answers<'q>(questions: &'q [Question], answers: &[Answer]) -> Vec<&'q Question> {
    let done: BTreeSet<i64> = answers
        .iter()
        .filter(|a| answered(a))
        .map(|a| a.question.id)
        .collect();
    questions
        .iter()
        .filter(|q| q.is_required() && !done.contains(&q.id))
        .collect()
}
