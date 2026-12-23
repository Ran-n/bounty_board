/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:52:55.366985
+ Revised: 	2026/12/21 02:58:21.768401
*/

//! How the window words what it shows: countdowns, how long ago, distances, prices, lists and the IDs worth
//! remembering (the Python app's `ui/formatting.py`). Nothing here draws.

use crate::money::TicketPrice;
use crate::python::numbers::parse_int;
use crate::text::{casefold, is_space, strip};
use bounty_board_i18n::{Moment, Translator};
use jiff::{Timestamp, tz::TimeZone};
use std::{collections::BTreeSet, fmt::Write as _};

const TARGET: &str = "bounty_board::words";
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// From this age on, a moment is its date.
const OLD_DAYS: i64 = 30;
/// From this distance on, a decimal says nothing.
const FAR_KM: f64 = 10.0;

/// The words of one language, with moments on one clock.
pub struct Words<'a> {
    translator: &'a Translator,
    zone: TimeZone,
}

/// The words in the language in use, on this PC's clock.
pub fn words() -> Words<'static> {
    Words::new(bounty_board_i18n::shared(), TimeZone::system())
}

impl<'a> Words<'a> {
    pub fn new(translator: &'a Translator, zone: TimeZone) -> Self {
        Self { translator, zone }
    }

    pub fn translator(&self) -> &'a Translator {
        self.translator
    }

    fn t(&self, key: &str) -> String {
        self.translator.t(key, &[])
    }

    /// `items` as one list within a sentence, with the language's own separator (", ", "、").
    pub fn listed<S: AsRef<str>>(&self, items: impl IntoIterator<Item = S>) -> String {
        let items: Vec<S> = items.into_iter().collect();
        let items: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
        items.join(&self.t("common.list_separator"))
    }

    /// `items` as a list ending in the language's "and": "A, B and C".
    pub fn listed_and<S: AsRef<str>>(&self, items: &[S]) -> String {
        match items {
            [] => String::new(),
            [only] => only.as_ref().to_owned(),
            [head @ .., last] => {
                let head = self.listed(head);
                let values: [(&str, &dyn std::fmt::Display); 2] =
                    [("head", &head), ("last", &last.as_ref())];
                self.translator.t("common.joined_last", &values)
            }
        }
    }

    /// Badge text of something `days` away: TODAY, TOMORROW, in Nd; `None` when past or undated.
    pub fn countdown(&self, days: Option<i64>) -> Option<String> {
        match days? {
            ..0 => None,
            0 => Some(self.t("badge.today")),
            1 => Some(self.t("badge.tomorrow")),
            days => Some(self.translator.t("badge.in_days", &[("days", &days)])),
        }
    }

    /// How long before `now` `then` was; its date from a month on.
    pub fn relative_time(&self, then: Timestamp, now: Timestamp) -> String {
        let seconds = now.duration_since(then).as_secs();
        let ago = |key: &str, unit: i64| self.translator.t(key, &[("count", &(seconds / unit))]);
        match seconds {
            ..MINUTE => self.t("time.just_now"),
            MINUTE..HOUR => ago("time.minutes_ago", MINUTE),
            HOUR..DAY => ago("time.hours_ago", HOUR),
            _ if seconds / DAY < OLD_DAYS => ago("time.days_ago", DAY),
            _ => self.date(then, "date"),
        }
    }

    /// `moment` as day and time.
    pub fn local_stamp(&self, moment: Timestamp) -> String {
        self.date(moment, "stamp")
    }

    /// `moment` on this clock in the language's `style`.
    pub fn date(&self, moment: Timestamp, style: &str) -> String {
        self.written(self.zone.to_datetime(moment).into(), style)
    }

    /// `moment` in the language's `style`; its plain date, and a line in the log, where the style can't show it.
    pub(crate) fn written(&self, moment: Moment, style: &str) -> String {
        let written = self.translator.format_date(moment, style);
        written.unwrap_or_else(|error| {
            tracing::error!(target: TARGET, "a date can't be shown in {style}: {error}");
            moment.date().to_string()
        })
    }

    pub fn distance(&self, km: Option<f64>) -> Option<String> {
        let km = km?;
        let digits = usize::from(km < FAR_KM);
        let value = self.translator.decimal(km, digits);
        Some(self.translator.t("unit.km", &[("value", &value)]))
    }

    /// Where a price came from, for the badge's tooltip.
    pub fn price_note(&self, price: Option<&TicketPrice>) -> String {
        let Some(price) = price else {
            return self.t("price.not_read");
        };
        let key = if price.money.is_some() {
            "price.found"
        } else {
            "price.none"
        };
        let checked = self.local_stamp(price.checked_at);
        self.translator.t(key, &[("checked", &checked)])
    }

    /// A store event type as shown: the official names stay, "Other" is translated.
    pub fn store_kind(&self, kind: &str) -> String {
        self.translator.label("store_kind", kind)
    }
}

/// Badge text for an entry price; `None` when none is known.
pub fn price_label(price: Option<&TicketPrice>) -> Option<String> {
    Some(price?.money.as_ref()?.label())
}

/// `text` cut at a word boundary within `limit` characters and closed with an ellipsis; whole when short.
pub fn shorten(text: &str, limit: usize) -> String {
    let Some(kept) = limit.checked_sub(1) else {
        return String::new();
    };
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let end = text
        .char_indices()
        .nth(kept)
        .map_or(text.len(), |(at, _)| at);
    let (cut, rest) = text.split_at(end);
    // A cut right after a word stays; else back to the last word's end (one long word has none to cut at).
    let words = match cut.rsplit_once(' ') {
        Some((head, _)) if !head.is_empty() && !rest.starts_with(is_space) => head,
        _ => cut,
    };
    format!(
        "{}…",
        words.trim_end_matches([' ', ',', ';', ':', '.', '-'])
    )
}

/// The IDs of open cards worth saving, sorted: those that still exist. While `existing` is `None` (the tab has
/// not read its data yet) every one is kept, so a tab never opened this run does not lose them.
pub fn remembered(
    ids: impl IntoIterator<Item = i64>,
    existing: Option<&BTreeSet<i64>>,
) -> Vec<i64> {
    let kept: BTreeSet<i64> = ids
        .into_iter()
        .filter(|id| existing.is_none_or(|existing| existing.contains(id)))
        .collect();
    kept.into_iter().collect()
}

/// The words between the commas of `text`, the first of those that differ only in case.
pub fn parse_keywords(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let words = text.split(',').map(strip);
    words
        .filter(|word| !word.is_empty() && seen.insert(casefold(word)))
        .map(str::to_owned)
        .collect()
}

/// The whole number `text` is, when it is one from `low` to `high`.
pub fn parse_bounded_int(text: &str, low: i64, high: i64) -> Option<i64> {
    parse_int(strip(text)).filter(|value| (low..=high).contains(value))
}

/// Google Maps' search for `place` (directions live there, not in the app).
pub fn maps_link(place: &str) -> String {
    let mut link = "https://www.google.com/maps/search/?api=1&query=".to_owned();
    for byte in place.bytes() {
        if byte.is_ascii_alphanumeric() || b"_.-~/".contains(&byte) {
            link.push(char::from(byte));
        } else {
            // Writing to a String can't fail.
            let _ = write!(link, "%{byte:02X}");
        }
    }
    link
}
