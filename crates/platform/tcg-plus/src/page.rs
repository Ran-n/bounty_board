/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.538100
+ Revised: 	2026/12/15 19:09:10.615564
*/

//! One store event's page as TCG+ answers it, and the master data's format names.
//!
//! `GET /api/user/event/{id}` answers `{"success": {"event": {...}, "count_applicants": N, "event_change_log":
//! [...]}}`. A change log entry is `{"updated_at": ..., "value": [{"item_name": "startDatetime", "old_value": ...,
//! "new_value": ...}]}`; known item names become the app's own field names, the rest are put in words. The
//! formats come as `game_format_ids`, named by the master data's `game_format`: `{"226": {"id": 226,
//! "format_name": "..."}}`.

use crate::TARGET;
use crate::json::special;
use crate::python_text::{clean_text, key_words, python_str, type_name};
use crate::values::{Unreadable, is_set, key, moment, python_int, whole_number};
use bounty_board_core::failures::SourceError;
use bounty_board_core::text::{single_spaced, strip};
use bounty_board_stores::{EventStatus, LoggedChange, StoreEventDetails};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// TCG+ `status_id` → status (master data `event_status`).
pub const STATUSES: [(i64, EventStatus); 5] = [
    (11, EventStatus::Accepting),
    (21, EventStatus::Closed),
    (31, EventStatus::Drawn),
    (51, EventStatus::Running),
    (61, EventStatus::Finished),
];
/// TCG+ change log item names the app has a name for.
pub const LOGGED_FIELDS: [(&str, &str); 8] = [
    ("startDatetime", "starts_at"),
    ("endDate", "end_date"),
    ("maxJoinCount", "capacity"),
    ("entryFee", "entry_fee"),
    ("applyStartDatetime", "registration_opens_at"),
    ("applyEndDatetime", "registration_closes_at"),
    ("eventSeriesTitle", "series"),
    ("streetAddress", "address"),
];
/// The flags that each mean players must prove who they are.
const IDENTITY_FLAGS: [&str; 4] = [
    "is_mynumber_auth_entry",
    "is_mynumber_auth_checkin",
    "event_application_face_recognition_setting",
    "checkin_face_recognition_setting",
];

/// Turns format IDs into names.
pub type FormatNames<'a> = dyn FnMut(&[i64]) -> Vec<String> + 'a;

/// The `success` object of an event page. `format_names` turns format IDs into names. `Err` (a layout error)
/// when it has no readable event.
pub fn parse_event_details(
    body: &Map<String, Value>,
    format_names: &mut FormatNames<'_>,
) -> Result<StoreEventDetails, SourceError> {
    let Some(Value::Object(event)) = body.get("event") else {
        return Err(SourceError::Layout(
            "TCG+ event page: no event in the answer".to_owned(),
        ));
    };
    read_details(body, event, format_names)
        .map_err(|why| SourceError::Layout(format!("TCG+ event page: unreadable event ({why})")))
}

fn read_details(
    body: &Map<String, Value>,
    event: &Map<String, Value>,
    format_names: &mut FormatNames<'_>,
) -> Result<StoreEventDetails, Unreadable> {
    // read in Python's order: the first unreadable field is the one named, and the formats (which can read the
    // master data) are named only once everything before them was read
    let event_id = python_int(key(event, "id")?)?;
    let status_id = whole_number(event.get("status_id"))?;
    let applicants = whole_number(body.get("count_applicants"))?;
    let capacity = if is_set(event.get("is_capacity_hidden")) {
        None // its maximum is never read
    } else {
        Some(whole_number(event.get("max_join_count"))?).filter(|capacity| *capacity != 0)
    };
    let registration_opens_at = moment(event.get("apply_start_datetime"))?;
    let registration_closes_at = moment(event.get("apply_end_datetime"))?;
    let formats = format_names(&format_ids(event.get("game_format_ids"))?);
    Ok(StoreEventDetails {
        event_id,
        status: STATUSES
            .iter()
            .find(|(id, _)| *id == status_id)
            .map_or(EventStatus::Unknown, |(_, s)| *s),
        applicants,
        capacity,
        full: is_set(event.get("is_over_max_join_count")),
        lottery: event.get("is_arriving_first") == Some(&Value::Bool(false)),
        registration_opens_at,
        registration_closes_at,
        formats,
        team_size: whole_number(event.get("team_count"))?.max(1),
        conditions: paragraphs(event.get("participation_condition_by_admin")),
        notes: paragraphs(event.get("notes")),
        description: paragraphs(event.get("user_excerpt")),
        phone: clean_text(event.get("phone_number")),
        banner_url: clean_text(event.get("series_header_img_url")),
        identity_check: IDENTITY_FLAGS.iter().any(|flag| is_set(event.get(*flag))),
        at_store_only: is_set(event.get("no_use_tcg_plus")),
        changes: changes(body.get("event_change_log")),
        read_at: None,
    })
}

/// The format IDs an event names, unreadable and zero ones left out. Python iterates whatever is there: a
/// list's items, a text's characters, an object's keys; a number or `true` can't be iterated.
fn format_ids(value: Option<&Value>) -> Result<Vec<i64>, Unreadable> {
    let items: Vec<Value> = match value {
        None => Vec::new(),
        Some(value) if !crate::values::truthy(value) => Vec::new(),
        Some(value) if special(value).is_some() => {
            return Err(Unreadable::Type(format!(
                "{} object is not iterable",
                type_name(value)
            )));
        }
        Some(Value::Array(items)) => items.clone(),
        Some(Value::String(text)) => text.chars().map(|c| Value::String(c.to_string())).collect(),
        Some(Value::Object(map)) => map.keys().map(|k| Value::String(k.clone())).collect(),
        Some(other) => {
            return Err(Unreadable::Type(format!(
                "{} object is not iterable",
                type_name(other)
            )));
        }
    };
    let ids: Vec<i64> = items
        .iter()
        .map(|item| whole_number(Some(item)))
        .collect::<Result<_, _>>()?;
    Ok(ids.into_iter().filter(|id| *id != 0).collect())
}

/// Format ID → name from the master data; `Err` (a layout error) when it has no formats.
pub fn parse_format_names(
    master: &Map<String, Value>,
) -> Result<HashMap<i64, String>, SourceError> {
    let Some(Value::Object(formats)) = master.get("game_format") else {
        return Err(SourceError::Layout(
            "TCG+ master data: no game formats".to_owned(),
        ));
    };
    let mut names = HashMap::new();
    for raw in formats.values().filter_map(Value::as_object) {
        let id = whole_number(raw.get("id")).map_err(|why| {
            SourceError::Layout(format!("TCG+ master data: unreadable format ({why})"))
        })?;
        let name = clean_text(raw.get("format_name"));
        if id != 0 && !name.is_empty() {
            names.insert(id, name);
        }
    }
    Ok(names)
}

/// Every logged field change, oldest first; an entry that can't be read (no time included) is skipped with a
/// warning.
fn changes(log: Option<&Value>) -> Vec<LoggedChange> {
    let Some(Value::Array(entries)) = log else {
        return Vec::new();
    };
    let mut changes = Vec::new();
    for entry in entries {
        match entry_changes(entry) {
            Ok(found) => changes.extend(found),
            Err(why) => {
                tracing::warn!(target: TARGET, "skipped unreadable TCG+ change log entry: {why}")
            }
        }
    }
    changes.sort_by_key(|change| change.at);
    changes
}

fn entry_changes(entry: &Value) -> Result<Vec<LoggedChange>, Unreadable> {
    let entry = subscript(entry)?;
    let at = moment(Some(key(entry, "updated_at")?))?
        .ok_or_else(|| Unreadable::Value("no updated_at".to_owned()))?;
    let items: Vec<&Value> = match key(entry, "value")? {
        Value::Array(items) => items.iter().collect(),
        Value::Object(map) if !map.is_empty() => {
            return Err(Unreadable::Type(
                "string indices must be integers, not 'str'".to_owned(),
            ));
        }
        Value::Object(_) => Vec::new(),
        Value::String(text) if text.is_empty() => Vec::new(),
        text @ Value::String(_) if special(text).is_none() => {
            return Err(Unreadable::Type(
                "string indices must be integers, not 'str'".to_owned(),
            ));
        }
        other => {
            return Err(Unreadable::Type(format!(
                "{} object is not iterable",
                type_name(other)
            )));
        }
    };
    items
        .into_iter()
        .map(|item| {
            let item = subscript(item)?;
            Ok(LoggedChange {
                at,
                field: field_name(&python_str(key(item, "item_name")?)),
                old: clean_text(item.get("old_value")),
                new: clean_text(item.get("new_value")),
            })
        })
        .collect()
}

/// `value` as an object to read keys from, or Python's `TypeError` for anything else.
fn subscript(value: &Value) -> Result<&Map<String, Value>, Unreadable> {
    value.as_object().ok_or_else(|| {
        Unreadable::Type(format!(
            "{} object is not subscriptable by a key",
            type_name(value)
        ))
    })
}

/// `startDatetime` → `starts_at`; an unknown `placeName` → "place name".
fn field_name(item: &str) -> String {
    LOGGED_FIELDS
        .iter()
        .find(|(name, _)| *name == item)
        .map_or_else(|| key_words(item), |(_, field)| (*field).to_owned())
}

/// Text with its line breaks kept, each line's spaces collapsed and blank runs cut to one empty line.
pub fn paragraphs(value: Option<&Value>) -> String {
    let Some(value) = value.filter(|value| crate::values::truthy(value)) else {
        return String::new();
    };
    let text = python_str(value).replace("\r\n", "\n");
    let lines: Vec<String> = text.split('\n').map(single_spaced).collect();
    let mut joined = lines.join("\n");
    while joined.contains("\n\n\n") {
        joined = joined.replace("\n\n\n", "\n\n");
    }
    strip(&joined).to_owned()
}
