/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.430392
+ Revised: 	2026/12/16 03:56:14.746318
*/

//! A TCG+ error answer: the fields it found fault with, its message codes with the values sent beside them, and
//! the refusal in words.

use super::{TARGET, TERMS};
use crate::python_text::{python_repr, python_str, quoted};
use crate::refusals;
use bounty_board_core::failures::Refusal;
use bounty_board_entries::{EntryOutcome, EntryResult};
use bounty_board_i18n::Translator;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::fmt;

/// TCG+ answered with an error body (`{"error": {...}}`).
#[derive(Clone, Debug, PartialEq)]
pub struct TcgPlusRefusal {
    pub status: u16,
    pub error: Map<String, Value>,
}

impl fmt::Display for TcgPlusRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HTTP {}", self.status)
    }
}

impl Refusal for TcgPlusRefusal {
    /// The refusal in words ([`refusals`]): TCG+'s message codes, else the faulty fields, else its status. Never
    /// a bare code, and never TCG+'s own sentences (server internals, in English): those are logged.
    fn reason(&self, translator: &Translator) -> String {
        let mut found = self.codes();
        if let Some(message) = self
            .error
            .get("message")
            .filter(|m| crate::values::truthy(m))
        {
            found.push((python_str(message), Vec::new()));
        }
        let (mut codes, sentences): (Vec<_>, Vec<_>) =
            found.into_iter().partition(|(code, _)| is_code(code));
        if !sentences.is_empty() {
            let said = python_repr(&Value::Array(
                sentences
                    .into_iter()
                    .map(|(text, _)| Value::String(text))
                    .collect(),
            ));
            tracing::warn!(target: TARGET, "TCG+ answered HTTP {} with {said}", self.status);
        }
        if codes.is_empty() {
            codes = self
                .fields()
                .into_iter()
                .map(|field| (field, Vec::new()))
                .collect();
        }
        if codes.is_empty() {
            return refusals::status_in(translator, self.status);
        }
        let mut said: Vec<String> = Vec::new();
        for (code, values) in &codes {
            let text = refusals::describe_in(translator, code, values);
            if !said.contains(&text) {
                said.push(text);
            }
        }
        said.join(" ")
    }
}

impl TcgPlusRefusal {
    pub fn new(status: u16, error: Map<String, Value>) -> Self {
        Self { status, error }
    }

    /// Fields TCG+ found fault with, e.g. `{"term_of_use"}`.
    pub fn fields(&self) -> BTreeSet<String> {
        match self.error.get("validations") {
            Some(Value::Object(fields)) => fields.keys().cloned().collect(),
            _ => BTreeSet::new(),
        }
    }

    /// TCG+'s message codes, each with the values sent beside it: its alert, each validation's (`"code|{json}"`),
    /// and exception messages.
    pub fn codes(&self) -> Vec<(String, Vec<(String, Value)>)> {
        let mut found: Vec<String> = Vec::new();
        if let Some(alert) = self.error.get("alert").filter(|a| crate::values::truthy(a)) {
            found.push(python_str(alert));
        }
        if let Some(Value::Object(fields)) = self.error.get("validations") {
            for messages in fields.values() {
                match messages {
                    Value::Array(messages) => found.extend(messages.iter().map(python_str)),
                    message => found.push(python_str(message)),
                }
            }
        }
        if let Some(Value::Array(exceptions)) = self.error.get("exception") {
            let messages = exceptions.iter().filter_map(|e| e.get("message"));
            found.extend(
                messages
                    .filter(|m| crate::values::truthy(m))
                    .map(python_str),
            );
        }
        found.iter().map(|message| code(message)).collect()
    }

    /// TCG+ has no such address at all (404 with no fields at fault), rather than refusing the request.
    pub fn no_route(&self) -> bool {
        self.status == 404 && self.fields().is_empty()
    }

    /// What the refusal means for an entry or a withdraw: new terms to accept on the site, an outcome of its own,
    /// or a refusal with its reason in `translator`'s words.
    pub fn result(&self, translator: &Translator) -> EntryResult {
        if TERMS.iter().any(|field| self.fields().contains(*field)) {
            return EntryResult::new(EntryOutcome::NeedsSite);
        }
        let codes: Vec<String> = self.codes().into_iter().map(|(code, _)| code).collect();
        if let Some(known) = refusals::outcome(&codes) {
            return EntryResult::new(known);
        }
        EntryResult::with_detail(EntryOutcome::Refused, self.reason(translator))
    }
}

/// What a TCG+ message code looks like (`EVEventAppliedUser002`, `penaltyUserMessage`); anything else is a
/// sentence.
fn is_code(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A TCG+ message (`"code"` or `"code|{json}"`) as its code and the values sent with it, in the order sent.
fn code(message: &str) -> (String, Vec<(String, Value)>) {
    let (code, raw) = message.split_once('|').unwrap_or((message, ""));
    let values = if raw.is_empty() {
        Vec::new()
    } else {
        let mut reader = serde_json::Deserializer::from_str(raw);
        let read = (&mut reader)
            .deserialize_any(OrderedObject)
            .and_then(|values| reader.end().map(|()| values));
        read.unwrap_or_else(|_| {
            tracing::warn!(target: TARGET, "TCG+ message {}: values unreadable", quoted(code));
            None
        })
        .unwrap_or_default()
    };
    (bounty_board_core::text::strip(code).to_owned(), values)
}

/// A JSON value read as `Some` object's fields in their order (a repeated name keeps its first place and its
/// last value, as Python's `dict` does), or `None` for any other value.
pub(crate) struct OrderedObject;

impl<'de> Visitor<'de> for OrderedObject {
    type Value = Option<Vec<(String, Value)>>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let mut fields: Vec<(String, Value)> = Vec::new();
        while let Some((name, value)) = map.next_entry::<String, Value>()? {
            match fields.iter_mut().find(|(known, _)| *known == name) {
                Some(field) => field.1 = value,
                None => fields.push((name, value)),
            }
        }
        Ok(Some(fields))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_seq<S: serde::de::SeqAccess<'de>>(self, mut seq: S) -> Result<Self::Value, S::Error> {
        while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
        Ok(None)
    }
}
