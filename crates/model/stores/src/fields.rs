/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:04.732225
+ Revised: 	2026/12/20 15:29:45.648073
*/

//! A store event's tracked fields in their stored form, and how a stored form is shown in the language in use.
//!
//! The stored form is the same in every language (`"Sat 04 Oct 2026 10:00"`, `"Free"`, `"yes"`), so switching
//! language never looks like a change; [`shown_value`] turns it into the language in use.

use crate::TARGET;
use crate::store_events::StoreEvent;
use bounty_board_core::money::Money;
use bounty_board_core::python::numbers::parse_int;
use bounty_board_core::text::split_whitespace;
use bounty_board_i18n::{Moment, Translator};
use jiff::ZonedDateTime;
use jiff::civil::{DateTime, Weekday};
use jiff::tz::TimeZone;

/// Tracked fields, in the order changes are reported; a change is recorded when a field's stored form changes.
pub const STORE_EVENT_FIELDS: [&str; 8] = [
    "starts_at",
    "address",
    "series",
    "entry_fee",
    "capacity",
    "lottery",
    "registration_opens_at",
    "cancelled",
];

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const FREE: &str = "Free";
const YES: &str = "yes";
const NO: &str = "no";
/// A flag's stored form, by its value as an index.
const NO_YES: [&str; 2] = [NO, YES];

/// Each tracked field's stored form, the registration opening on this PC's clock (as its alert shows it) and the
/// start on the store's own clock (as the alert shows that).
pub fn stored_fields(event: &StoreEvent) -> [(&'static str, String); 8] {
    stored_fields_in(event, &TimeZone::system())
}

/// [`stored_fields`] with the registration opening on `local`'s clock.
pub fn stored_fields_in(event: &StoreEvent, local: &TimeZone) -> [(&'static str, String); 8] {
    let opens = event
        .registration_opens_at
        .map(|moment| moment.to_zoned_datetime(local.clone()));
    let values = [
        when(Some(&event.starts_at)),
        event.address.clone(),
        event.series.clone(),
        fee(event.entry_fee.as_ref()),
        event.capacity.map_or_else(String::new, |c| c.to_string()),
        NO_YES[usize::from(event.lottery)].to_owned(),
        when(opens.as_ref()),
        NO_YES[usize::from(event.cancelled)].to_owned(),
    ];
    let mut out = STORE_EVENT_FIELDS.map(|name| (name, String::new()));
    for ((_, slot), value) in out.iter_mut().zip(values) {
        *slot = value;
    }
    out
}

/// The entry fee as shown, in the language in use ("Free" for zero).
pub fn fee_text(fee_value: Option<&Money>) -> String {
    shown_value("entry_fee", &fee(fee_value))
}

fn fee(fee: Option<&Money>) -> String {
    fee.map_or_else(String::new, fee_value)
}

/// A fee's stored form.
pub(crate) fn fee_value(fee: &Money) -> String {
    if fee.amount_minor == 0 {
        FREE.to_owned()
    } else {
        fee.label()
    }
}

/// Language-neutral form (`"Sat 04 Oct 2026 10:00"`), whatever the system locale; empty for none.
fn when(moment: Option<&ZonedDateTime>) -> String {
    let Some(moment) = moment else {
        return String::new();
    };
    let weekday = WEEKDAYS[weekday_index(moment.weekday())];
    let month = MONTHS[usize::from(moment.month().unsigned_abs()) - 1];
    format!(
        "{weekday} {:02} {month} {:04} {:02}:{:02}",
        moment.day(),
        moment.year(),
        moment.hour(),
        moment.minute()
    )
}

/// A stored field value (see [`STORE_EVENT_FIELDS`]) in the language in use; other values unchanged.
pub fn shown_value(name: &str, stored: &str) -> String {
    shown_value_in(bounty_board_i18n::shared(), name, stored)
}

/// [`shown_value`] in `translator`'s language.
pub fn shown_value_in(translator: &Translator, name: &str, stored: &str) -> String {
    if stored == FREE && name == "entry_fee" {
        return translator.t("store.free", &[]);
    }
    if (stored == YES || stored == NO) && (name == "lottery" || name == "cancelled") {
        let key = if stored == YES {
            "common.yes"
        } else {
            "common.no"
        };
        return translator.t(key, &[]);
    }
    if !stored.is_empty() && (name == "starts_at" || name == "registration_opens_at") {
        return parse_when(stored).map_or_else(
            || stored.to_owned(),
            |moment| shown_when(translator, Moment::DateTime(moment), stored),
        );
    }
    stored.to_owned()
}

/// `moment` in the language's weekday, date and time; `stored` (and an error logged) when the language can't write
/// it.
pub(crate) fn shown_when(translator: &Translator, moment: Moment, stored: &str) -> String {
    translator
        .format_date(moment, "weekday_date_time")
        .unwrap_or_else(|error| {
            tracing::error!(target: TARGET, "the moment {stored} can't be shown: {error}");
            stored.to_owned()
        })
}

/// The moment a stored `"Sat 04 Oct 2026 10:00"` names; `None` when it isn't one (or its weekday is wrong).
fn parse_when(text: &str) -> Option<DateTime> {
    let parts: Vec<&str> = split_whitespace(text).collect();
    let [weekday, day, month, year, clock] = parts.as_slice() else {
        return None;
    };
    let clock: Vec<&str> = clock.split(':').collect();
    let [hour, minute] = clock.as_slice() else {
        return None;
    };
    let month = MONTHS.iter().position(|name| name == month)? + 1;
    let moment = DateTime::new(
        i16::try_from(parse_int(year)?).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(parse_int(day)?).ok()?,
        i8::try_from(parse_int(hour)?).ok()?,
        i8::try_from(parse_int(minute)?).ok()?,
        0,
        0,
    )
    .ok()?;
    let in_python_range = (1..=9999).contains(&moment.year());
    let named = WEEKDAYS[weekday_index(moment.weekday())] == *weekday;
    (in_python_range && named).then_some(moment)
}

fn weekday_index(weekday: Weekday) -> usize {
    usize::from(weekday.to_monday_zero_offset().unsigned_abs())
}
