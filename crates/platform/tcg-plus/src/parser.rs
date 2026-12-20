/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.615389
+ Revised: 	2026/12/20 01:12:04.142276
*/

//! Bandai TCG+ event list JSON → [`StoreEvent`].
//!
//! `GET api.bandai-tcg-plus.com/api/user/event/list` answers `{"success": {"event_list": [...], "total": N}}`.
//! Each event carries:
//!
//! - `start_datetime` as local wall time plus `timezone` (an IANA name);
//! - `apply_start_datetime` / `event_created_at` with a UTC offset;
//! - `event_place_geo` `{"x": latitude, "y": longitude}` (`place_geo` as fallback);
//! - `entryFee` "7.000" with `entry_fee_currency_code` ("eur", "EUR" or "€");
//! - `is_arriving_first` false for lottery entry; `is_capacity_hidden`.
//!
//! Online events have no venue and are skipped. An event this parser can't read (or an item that isn't an event
//! at all) is skipped with a warning, so one odd entry doesn't lose the rest.

use crate::TARGET;
use crate::fee::entry_fee;
use crate::isoformat::from_iso_format;
use crate::values::clean_text;
use crate::values::{LAST_INSTANT, clamped_int, is_set, key, moment, passed_over};
use bounty_board_core::geo::Coordinates;
use bounty_board_core::python::json::as_text;
use bounty_board_core::python::json::{python_repr, python_str};
use bounty_board_core::python::values::type_name;
use bounty_board_core::python::values::{
    Unreadable, by_text_key, python_float_of, python_int, truthy,
};
use bounty_board_stores::StoreEvent;
use jiff::ZonedDateTime;
use jiff::tz::TimeZone;
use serde_json::{Map, Value};

/// The answer doesn't have the expected shape: Python's `ResponseError` text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ResponseError(pub String);

/// Events on one page of results, and how many results there are in total.
pub fn parse_event_list(payload: &Value) -> Result<(Vec<StoreEvent>, i64), ResponseError> {
    let (raw_events, total) = list_and_total(payload)
        .map_err(|why| ResponseError(format!("unexpected event list response: {why}")))?;
    let Value::Array(raw_events) = raw_events else {
        return Err(ResponseError("event_list is not a list".to_owned()));
    };
    let mut events = Vec::new();
    for raw in raw_events {
        match parse_event(raw) {
            Ok(Some(event)) => events.push(event),
            Ok(None) => {}
            Err(why) => {
                tracing::warn!(target: TARGET, "skipped unreadable TCG+ event {}: {why}", id_of(raw));
            }
        }
    }
    Ok((events, total))
}

fn list_and_total(payload: &Value) -> Result<(&Value, i64), Unreadable> {
    let body = object(payload)?;
    let body = key(body, "success")?;
    let fields = object(body)?;
    let raw_events = key(fields, "event_list")?;
    let total = match fields.get("total") {
        Some(total) if truthy(total) => clamped_int(total)?,
        _ => 0,
    };
    Ok((raw_events, total))
}

/// `value` as an object to read a key from, or Python's `TypeError` for `value["key"]` on anything else.
fn object(value: &Value) -> Result<&Map<String, Value>, Unreadable> {
    value.as_object().ok_or_else(|| by_text_key(value))
}

/// One event; `None` for online events (no venue). `Err` when it can't be read.
pub fn parse_event(raw: &Value) -> Result<Option<StoreEvent>, Unreadable> {
    let Some(raw) = raw.as_object() else {
        return Err(Unreadable::Type(format!(
            "{} object has no attribute 'get'",
            type_name(raw)
        )));
    };
    let online = raw
        .get("online_flag")
        .map_or_else(|| "0".to_owned(), python_str);
    if online == "1" {
        return Ok(None);
    }
    let zone = zone(key(raw, "timezone")?)?;
    let id = python_int(key(raw, "id")?)?;
    let store_id = python_int(key(raw, "organizer_id")?)?;
    let starts_at = starts_at(key(raw, "start_datetime")?, zone)?;
    Ok(Some(StoreEvent {
        id,
        store_id,
        store_name: clean_text(raw.get("organizer_name")),
        series: clean_text(raw.get("event_series_title")),
        starts_at,
        address: address(raw),
        coordinates: place(raw)?,
        entry_fee: entry_fee(raw.get("entryFee"), raw.get("entry_fee_currency_code")),
        capacity: if is_set(raw.get("is_capacity_hidden")) {
            None
        } else {
            positive(raw.get("max_join_count"))?
        },
        lottery: raw.get("is_arriving_first") == Some(&Value::Bool(false)),
        registration_opens_at: moment(raw.get("apply_start_datetime"))?,
        cancelled: is_set(raw.get("is_canceled")),
        store_link: Some(clean_text(raw.get("organizer_url")))
            .filter(|link| !link.is_empty())
            .unwrap_or_else(|| clean_text(raw.get("organizer_sns_url"))),
        listed_at: moment(raw.get("event_created_at"))?,
    }))
}

/// The time zone an IANA name names (Python's `ZoneInfo`).
fn zone(name: &Value) -> Result<TimeZone, Unreadable> {
    let Some(name) = as_text(name) else {
        return Err(Unreadable::Type(format!(
            "expected str, not {}",
            type_name(name)
        )));
    };
    TimeZone::get(name).map_err(|_| Unreadable::key(&format!("No time zone found with key {name}")))
}

/// The wall time TCG+ gives, on the store's clock (any offset in the text is ignored, as Python's `replace`).
///
/// A wall time the change to summer time skips (02:30 on the last Sunday of March in Madrid) is the instant Python
/// gives it (the offset before the change, `fold=0`) and reads as that instant on the store's clock (03:30). Python
/// kept 02:30 on the fresh event only: its repository stores the instant and reads it back at 03:30, so the next
/// check reported the start as changed. Here it reads 03:30 from the first sight on (`goldens/event_list.json`,
/// `gap_starts`).
fn starts_at(text: &Value, zone: TimeZone) -> Result<ZonedDateTime, Unreadable> {
    let Some(text) = as_text(text) else {
        return Err(Unreadable::Type(format!(
            "fromisoformat: argument must be str, not {}",
            type_name(text)
        )));
    };
    let parsed = from_iso_format(text).ok_or_else(|| {
        Unreadable::Value(format!(
            "Invalid isoformat string: {}",
            python_repr(&Value::String(text.to_owned()))
        ))
    })?;
    Ok(parsed.wall.to_zoned_datetime(zone.clone()).unwrap_or_else(|error| {
        // only a wall time past jiff's last instant (Python's last is a day later) has no place on a clock
        tracing::warn!(target: TARGET, "TCG+ start {text} on the store's clock: {error}; read as {LAST_INSTANT}");
        LAST_INSTANT.to_zoned_datetime(zone)
    }))
}

fn id_of(raw: &Value) -> String {
    raw.as_object().map_or_else(
        || "?".to_owned(),
        |raw| raw.get("id").map_or_else(|| "None".to_owned(), python_str),
    )
}

fn address(raw: &Map<String, Value>) -> String {
    let joined = |parts: [String; 2], separator: &str| {
        parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(separator)
    };
    let town = joined(
        [
            clean_text(raw.get("postcode")),
            clean_text(raw.get("city_code")),
        ],
        " ",
    );
    joined([clean_text(raw.get("street_address")), town], ", ")
}

/// The event's place: `event_place_geo`, or `place_geo` when that is none.
fn place(raw: &Map<String, Value>) -> Result<Option<Coordinates>, Unreadable> {
    match coordinates(raw.get("event_place_geo"))? {
        None => coordinates(raw.get("place_geo")),
        found => Ok(found),
    }
}

/// A place TCG+ gives as `{"x": latitude, "y": longitude}`; `None` when it isn't one, is off the globe, or is
/// the 0, 0 TCG+ puts for no place. `Err` for an integer too large for a float, which Python let through.
fn coordinates(geo: Option<&Value>) -> Result<Option<Coordinates>, Unreadable> {
    let Some(geo) = geo.and_then(Value::as_object) else {
        return Ok(None);
    };
    // read in Python's order: a missing or unreadable latitude ends it before the longitude is read
    let Some(latitude) = degrees(geo.get("x"))? else {
        return Ok(None);
    };
    let Some(longitude) = degrees(geo.get("y"))? else {
        return Ok(None);
    };
    let on_globe = (-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude);
    Ok((on_globe && !(latitude == 0.0 && longitude == 0.0))
        .then(|| Coordinates::new(latitude, longitude)))
}

/// One coordinate ([`python_float_of`]); `None` when missing or unreadable, `Err` on an overflow.
fn degrees(value: Option<&Value>) -> Result<Option<f64>, Unreadable> {
    value.map_or(Ok(None), |value| passed_over(python_float_of(value)))
}

/// A count above zero ([`clamped_int`]); `None` for anything else, `Err` for an infinity (Python let its
/// `OverflowError` through).
fn positive(value: Option<&Value>) -> Result<Option<i64>, Unreadable> {
    let Some(value) = value else {
        return Ok(None);
    };
    Ok(passed_over(clamped_int(value))?.filter(|number| *number > 0))
}
