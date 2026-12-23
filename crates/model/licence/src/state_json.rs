/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.054665
+ Revised: 	2026/12/15 16:04:50.630428
*/

//! The saved licence state as the Python app writes it, byte for byte: one compact JSON object
//! (`json.dumps(…, separators=(",", ":"))`, every character past ASCII escaped) with the fields in their order,
//! and the times as Python's `isoformat` writes them (`2026-11-14T12:00:00+00:00`, microseconds only when there
//! are some).
//!
//! Whatever Python's `LicenceState.from_json` loads loads here too, and an unchanged field is saved back as
//! Python saves it ([`WrittenForms`]): a text field holding another kind of JSON value (held as Python's `str()`
//! of it), a time without an offset (held as UTC, where Python fails on first use)
//! or with another one, and a whole number past 64 bits (held at the nearest 64-bit one, which decides the same).
//! Python refuses the same damage: a time that isn't one, a refusal it doesn't know, a count that isn't whole.

use crate::python_json::{Json, dumps, loads, quoted};
use crate::python_time::{PythonTime, fromisoformat};
use crate::state::LicenceState;
use crate::status::Refusal;
use jiff::Timestamp;
use std::fmt;

/// What isn't a saved state.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a saved licence state: {0}")]
pub struct StateError(String);

/// A field's value as the app holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Held {
    Text(Option<String>),
    Time(Option<Timestamp>),
    Integer(i64),
}

/// How the loaded file wrote the fields the app holds differently from how it writes them (another kind of value
/// in a text field, a time with another offset or none, a whole number past 64 bits): while a field still holds
/// what was loaded, it is saved back as it was written.
///
/// Never part of what a state is: two states that hold the same are equal whatever their forms; the forms are
/// never shown (they may hold the token).
#[derive(Clone, Default)]
pub struct WrittenForms(Vec<(&'static str, Held, String)>);

impl WrittenForms {
    fn keep(&mut self, name: &'static str, held: Held, written: String) {
        self.0.push((name, held, written));
    }

    /// How `name` is written while it holds `held`, when the file wrote it another way.
    fn form(&self, name: &str, held: &Held) -> Option<&str> {
        self.0
            .iter()
            .find(|(field, kept, _)| *field == name && kept == held)
            .map(|(_, _, written)| written.as_str())
    }
}

/// How `json.dumps` writes the values of another kind than text that Python counts as false.
const FALSY: [&str; 6] = ["0", "0.0", "-0.0", "false", "[]", "{}"];

impl LicenceState {
    /// The activation when Python holds it as text; another kind of value never equals a token's `act`.
    pub(crate) fn activation_text(&self) -> Option<&str> {
        let activation = self.activation.as_deref()?;
        let held = Held::Text(Some(activation.to_owned()));
        let form = self.written.form("activation", &held);
        form.is_none_or(|written| written.starts_with('"'))
            .then_some(activation)
    }

    /// Whether there is an activation Python counts as true (`if state.activation`): not an empty text, nor a
    /// zero, `false` or an empty list or object.
    pub(crate) fn has_activation(&self) -> bool {
        let Some(activation) = self.activation.as_deref() else {
            return false;
        };
        let held = Held::Text(Some(activation.to_owned()));
        match self.written.form("activation", &held) {
            Some(written) if !written.starts_with('"') => !FALSY.contains(&written),
            _ => !activation.is_empty(),
        }
    }
}

impl PartialEq for WrittenForms {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for WrittenForms {}

impl fmt::Debug for WrittenForms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|(name, _, _)| name))
            .finish()
    }
}

impl LicenceState {
    /// The state as it is saved.
    pub fn to_json(&self) -> Vec<u8> {
        let fields = [
            ("device_key", Held::Text(self.device_key.clone())),
            ("activation", Held::Text(self.activation.clone())),
            ("token", Held::Text(self.token.clone())),
            ("latest_seen", Held::Time(self.latest_seen)),
            ("last_seen", Held::Time(self.last_seen)),
            ("rewound_seconds", Held::Integer(self.rewound_seconds)),
            (
                "clock_offset_seconds",
                Held::Integer(self.clock_offset_seconds),
            ),
            ("last_check", Held::Time(self.last_check)),
            (
                "refusal",
                Held::Text(self.refusal.map(|refusal| refusal.as_str().to_owned())),
            ),
            ("refusal_at", Held::Time(self.refusal_at)),
        ];
        let body: Vec<String> = fields
            .iter()
            .map(|(name, held)| {
                let value = self
                    .written
                    .form(name, held)
                    .map_or_else(|| written(held), str::to_owned);
                format!("\"{name}\":{value}")
            })
            .collect();
        format!("{{{}}}", body.join(",")).into_bytes()
    }

    /// The state saved as `raw`; a field it doesn't have keeps its default, one it doesn't know is skipped.
    pub fn from_json(raw: &[u8]) -> Result<Self, StateError> {
        let data = loads(raw).map_err(StateError)?;
        if !matches!(data, Json::Object(_)) {
            return Err(StateError("not an object".to_owned()));
        }
        let mut written = WrittenForms::default();
        Ok(Self {
            device_key: read_text(&data, "device_key", &mut written),
            activation: read_text(&data, "activation", &mut written),
            token: read_text(&data, "token", &mut written),
            latest_seen: read_time(&data, "latest_seen", &mut written)?,
            last_seen: read_time(&data, "last_seen", &mut written)?,
            rewound_seconds: read_integer(&data, "rewound_seconds", &mut written)?,
            clock_offset_seconds: read_integer(&data, "clock_offset_seconds", &mut written)?,
            last_check: read_time(&data, "last_check", &mut written)?,
            refusal: read_refusal(&data)?,
            refusal_at: read_time(&data, "refusal_at", &mut written)?,
            written,
        })
    }
}

/// A field as the app writes what it holds.
fn written(held: &Held) -> String {
    match held {
        Held::Text(text) => text.as_deref().map_or_else(|| "null".to_owned(), quoted),
        Held::Time(time) => {
            time.map_or_else(|| "null".to_owned(), |moment| quoted(&isoformat(moment)))
        }
        Held::Integer(number) => number.to_string(),
    }
}

/// `moment` as Python's `isoformat` writes a UTC time: microseconds only when there are some.
pub(crate) fn isoformat(moment: Timestamp) -> String {
    PythonTime::utc(moment).isoformat()
}

/// A text field: any JSON value Python keeps as it is; another kind than text is held as Python's `str()` of it.
fn read_text(data: &Json, name: &'static str, written: &mut WrittenForms) -> Option<String> {
    let value = data.get(name)?;
    if let Some(text) = value.as_text() {
        return Some(text);
    }
    if *value == Json::Null {
        return None;
    }
    let held = value.python_str();
    written.keep(name, Held::Text(Some(held.clone())), dumps(value));
    Some(held)
}

fn read_time(
    data: &Json,
    name: &'static str,
    written: &mut WrittenForms,
) -> Result<Option<Timestamp>, StateError> {
    let text = match data.get(name) {
        None | Some(Json::Null) => return Ok(None),
        Some(Json::Text(text)) => text,
        Some(other) => return Err(StateError(format!("{name} is not text: {}", dumps(other)))),
    };
    let time = fromisoformat(text).ok_or_else(|| {
        StateError(format!(
            "{name}: {} is not an ISO time",
            String::from_utf16_lossy(text)
        ))
    })?;
    let moment = time.timestamp();
    let python = time.isoformat();
    if python != isoformat(moment) {
        written.keep(name, Held::Time(Some(moment)), quoted(&python));
    }
    Ok(Some(moment))
}

/// A whole number, `true` and `false` not counted; one past 64 bits is held at the nearest 64-bit one.
fn read_integer(
    data: &Json,
    name: &'static str,
    written: &mut WrittenForms,
) -> Result<i64, StateError> {
    let digits = match data.get(name) {
        None => return Ok(0),
        Some(Json::Int(digits)) => digits,
        Some(other) => return Err(StateError(format!("not an integer: {}", dumps(other)))),
    };
    let number = digits.parse().unwrap_or(if digits.starts_with('-') {
        i64::MIN
    } else {
        i64::MAX
    });
    if number.to_string() != *digits {
        written.keep(name, Held::Integer(number), digits.clone());
    }
    Ok(number)
}

fn read_refusal(data: &Json) -> Result<Option<Refusal>, StateError> {
    match data.get("refusal") {
        None | Some(Json::Null) => Ok(None),
        Some(value) => value
            .as_text()
            .and_then(|name| Refusal::from_name(&name))
            .map(Some)
            .ok_or_else(|| StateError(format!("{} is not a refusal", dumps(value)))),
    }
}
