/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.406097
+ Revised: 	2026/12/20 01:12:00.572371
*/

//! The questions TCG+ asks before entering an event, and the answers as its site sends them.

use super::request::{Call, Failure};
use super::{TARGET, TcgPlusAccounts};
use crate::values::whole_number;
use bounty_board_core::failures::Refusal;
use bounty_board_core::python::json::{python_repr, python_str};
use bounty_board_core::python::values::{python_int, truthy};
use bounty_board_entries::{Answer, Question, QuestionKind, Questionnaire, Required};
use serde_json::{Map, Value};

/// Question `type` (master data `input_type_en`: checkbox, textarea, radio, number, pulldown) to its kind; a
/// pulldown is shown as a single choice too.
pub const INPUT_TYPES: [(i64, QuestionKind); 5] = [
    (2, QuestionKind::Multiple),
    (3, QuestionKind::Text),
    (4, QuestionKind::Single),
    (5, QuestionKind::Number),
    (6, QuestionKind::Single),
];

impl TcgPlusAccounts {
    pub(crate) fn questionnaire(
        &self,
        token: &str,
        event_id: i64,
    ) -> Result<Questionnaire, Failure> {
        let path = format!("/user/event/{event_id}/before_application_questionnaire");
        let body = match self.request(&Call::get(&path).token(token)) {
            Ok(body) => body,
            Err(Failure::Refused(refusal)) if refusal.status == 404 => {
                tracing::debug!(target: TARGET, "TCG+ event {event_id} has no questionnaire");
                return Ok(Questionnaire::default());
            }
            Err(Failure::Refused(refusal)) => {
                let reason = refusal.reason(self.translator);
                tracing::warn!(target: TARGET, "TCG+ questionnaire of event {event_id} refused: {reason}");
                return Err(Failure::Refused(refusal));
            }
            Err(other) => return Err(other),
        };
        read_questionnaire(event_id, &body)
    }
}

pub(crate) fn read_questionnaire(
    event_id: i64,
    body: &Map<String, Value>,
) -> Result<Questionnaire, Failure> {
    let Some(Value::Array(items)) = body.get("items").filter(|items| truthy(items)) else {
        return Ok(Questionnaire::default());
    };
    tracing::info!(
        target: TARGET,
        "TCG+ event {event_id} has a questionnaire ({} questions)",
        items.len()
    );
    let mut ordered = Vec::with_capacity(items.len());
    for item in items {
        let order = match item {
            Value::Object(fields) => whole_number(fields.get("order")).map_err(|error| {
                Failure::layout(format!(
                    "TCG+ questionnaire of event {event_id}: {}",
                    error.name_and_text()
                ))
            })?,
            _ => 0,
        };
        ordered.push((order, item));
    }
    ordered.sort_by_key(|(order, _)| *order);
    let mut questionnaire = Questionnaire::default();
    for (_, item) in ordered {
        match question(event_id, item)? {
            Some(question) => questionnaire.questions.push(question),
            None => questionnaire.unsupported = true,
        }
    }
    // line breaks kept: it can run to paragraphs
    questionnaire.intro = body
        .get("questionnaire_summary")
        .filter(|intro| truthy(intro))
        .map(|intro| bounty_board_core::text::strip(&python_str(intro)).to_owned())
        .unwrap_or_default();
    Ok(questionnaire)
}

/// One questionnaire item; `None` when the app can't show it (logged).
fn question(event_id: i64, item: &Value) -> Result<Option<Question>, Failure> {
    let broken =
        |what: String| Failure::layout(format!("TCG+ questionnaire of event {event_id}: {what}"));
    let Some(fields) = item.as_object().filter(|fields| has_parts(fields)) else {
        return Err(broken("a question without id, type or title".to_owned()));
    };
    let id = python_int(&fields["id"])
        .map_err(|_| broken(format!("question id {}", python_repr(&fields["id"]))))?;
    let kind_number =
        whole_number(Some(&fields["type"])).map_err(|error| broken(error.name_and_text()))?;
    let Some(kind) = kind_of(kind_number) else {
        tracing::warn!(
            target: TARGET,
            "TCG+ event {event_id}: question {id} has an unknown type {}; entry left to the site",
            python_repr(&fields["type"])
        );
        return Ok(None);
    };
    if fields.get("sub_questions").is_some_and(truthy) {
        tracing::warn!(
            target: TARGET,
            "TCG+ event {event_id}: question {id} has follow-up questions; entry left to the site"
        );
        return Ok(None);
    }
    let options =
        options(fields, kind).ok_or_else(|| broken(format!("question {id} has no choices")))?;
    let mut question = Question::new(id, kind, python_str(&fields["title"])).with_options(options);
    if fields.get("required").is_some_and(truthy) {
        question.required = Required::Yes;
    }
    Ok(Some(question))
}

/// Whether the item has its id, type and title (none of them `null` or `""`).
fn has_parts(fields: &Map<String, Value>) -> bool {
    ["id", "type", "title"].iter().all(|name| {
        fields
            .get(*name)
            .is_some_and(|value| !value.is_null() && value.as_str() != Some(""))
    })
}

fn kind_of(number: i64) -> Option<QuestionKind> {
    INPUT_TYPES
        .iter()
        .find(|(known, _)| *known == number)
        .map(|(_, kind)| *kind)
}

/// The question's choices; `None` when they aren't a list, or a choice question has none.
fn options(fields: &Map<String, Value>, kind: QuestionKind) -> Option<Vec<String>> {
    let options = match fields.get("answer_list").filter(|list| truthy(list)) {
        None => Vec::new(),
        Some(Value::Array(options)) => options.iter().map(python_str).collect(),
        Some(_) => return None,
    };
    let choice = matches!(kind, QuestionKind::Single | QuestionKind::Multiple);
    (!(choice && options.is_empty())).then_some(options)
}

/// The answers as the TCG+ site sends them (`questionnaire_items`, a JSON array as text), sorted by question id.
pub fn answer_items(answers: &[Answer]) -> String {
    let mut sorted: Vec<&Answer> = answers.iter().collect();
    sorted.sort_by_key(|answer| answer.question.id);
    let items: Vec<String> = sorted
        .into_iter()
        .map(|answer| {
            super::request::object(&[
                ("id", text(&answer.question.id.to_string())),
                ("answer", text(&answer.values.join(","))),
                ("title", text(&answer.question.title)),
            ])
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// `value` as a JSON string.
pub(crate) fn text(value: &str) -> String {
    Value::String(value.to_owned()).to_string()
}
