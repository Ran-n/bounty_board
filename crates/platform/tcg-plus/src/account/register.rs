/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.455104
+ Revised: 	2026/12/16 03:56:14.772449
*/

//! Entering an event: the answers, the TCG+ app version its site sends, and what the answer means.

use super::questionnaire::{answer_items, text};
use super::request::{Call, Failure, object};
use super::{TcgPlusAccounts, WAITING_LIST};
use crate::python_text::{quoted, type_name};
use bounty_board_entries::{Answer, EntryOutcome, EntryResult};
use serde_json::{Map, Value};
use std::sync::PoisonError;

impl TcgPlusAccounts {
    /// The TCG+ app version its site sends with every entry (from its master data, read once).
    fn version(&self) -> Result<String, Failure> {
        let mut known = self
            .app_version
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if known.is_empty() {
            let body = self.request(&Call::get("/masterdata"))?;
            *known = master_version(&Value::Object(body))?;
        }
        Ok(known.clone())
    }

    pub(crate) fn entering(
        &self,
        token: &str,
        event_id: i64,
        answers: &[Answer],
    ) -> Result<EntryResult, Failure> {
        let body = object(&[
            ("questionnaire_items", answer_items(answers)),
            ("pref_code_for_add_points", "null".to_owned()),
            ("app_version", text(&self.version()?)),
        ]);
        let path = format!("/user/event/apply/{event_id}");
        let answer = match self.write(&Call::post(&path, token, body)) {
            Ok(answer) => answer,
            Err(Failure::Refused(refusal)) => return Ok(refusal.result(self.translator)),
            Err(other) => return Err(other),
        };
        if answer.get("not_registered_address") == Some(&Value::Bool(true)) {
            return Ok(EntryResult::new(EntryOutcome::NeedsAddress));
        }
        let waiting = answer.get("team_status").and_then(Value::as_str) == Some(WAITING_LIST);
        Ok(EntryResult::new(if waiting {
            EntryOutcome::Waitlisted
        } else {
            EntryOutcome::Registered
        }))
    }

    /// A write, sent while no other is out.
    pub(crate) fn write(&self, call: &Call<'_>) -> Result<Map<String, Value>, Failure> {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        self.request(call)
    }
}

/// The app version in the master data's answer; a missing part names Python's error, as the Python app did.
fn master_version(body: &Value) -> Result<String, Failure> {
    let path = [
        Step::Key("master"),
        Step::Key("app_version"),
        Step::First,
        Step::Key("value"),
    ];
    let value = path
        .iter()
        .try_fold(body.clone(), |value, step| step.of(&value))
        .map_err(|cause| Failure::layout(format!("TCG+ master data: no app version ({cause})")))?;
    Ok(crate::python_text::python_str(&value))
}

/// One step into the master data, as Python's `[...]` takes it.
#[derive(Clone, Copy)]
enum Step {
    /// `["name"]`.
    Key(&'static str),
    /// `[0]`.
    First,
}

impl Step {
    /// The part this step reaches, or the `repr` of the error Python raised (`KeyError('master')`…).
    fn of(self, value: &Value) -> Result<Value, String> {
        match (self, value) {
            (Self::Key(key), Value::Object(map)) => map
                .get(key)
                .cloned()
                .ok_or_else(|| format!("KeyError({})", quoted(key))),
            (Self::First, Value::Object(_)) => Err("KeyError(0)".to_owned()),
            (Self::First, Value::Array(items)) => items
                .first()
                .cloned()
                .ok_or_else(|| "IndexError('list index out of range')".to_owned()),
            (Self::First, Value::String(text)) => text
                .chars()
                .next()
                .map(|c| Value::String(c.to_string()))
                .ok_or_else(|| "IndexError('string index out of range')".to_owned()),
            (Self::Key(_), Value::Array(_)) => {
                Err("TypeError('list indices must be integers or slices, not str')".to_owned())
            }
            (Self::Key(_), Value::String(_)) => {
                Err("TypeError(\"string indices must be integers, not 'str'\")".to_owned())
            }
            (_, other) => Err(format!(
                "TypeError(\"{} object is not subscriptable\")",
                type_name(other)
            )),
        }
    }
}
