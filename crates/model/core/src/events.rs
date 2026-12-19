/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:56:59.787003
+ Revised: 	2026/12/15 12:56:59.787003
*/

//! The value objects scraped from the official events site: pure data, no I/O. An [`EventPage`] is one card on
//! /events/; a [`Regional`] is one tournament listed with a date and venue on a tournament page. The name is
//! historical: besides Regionals, Treasure Cup and Extra Grand Battle pages list their venues the same way. Which
//! kind it is comes from the page title ([`tournament_type`]), so it is never stored twice.

use crate::text;

/// The tournament type of Regionals.
pub const REGIONAL: &str = "Regional";
/// Known tournament types, in display order. Anything else is shown as [`OTHER_TOURNAMENT`].
pub const TOURNAMENT_TYPES: [&str; 3] = [REGIONAL, "Treasure Cup", "Extra Grand Battle"];
/// The type of a tournament page whose title names none of [`TOURNAMENT_TYPES`].
pub const OTHER_TOURNAMENT: &str = "Tournament";

/// Regional fields whose changes are tracked and reported.
pub const REGIONAL_FIELDS: [&str; 5] =
    ["region", "date_text", "venue", "link", "registration_note"];
/// Event page fields whose changes are tracked and reported.
pub const PAGE_FIELDS: [&str; 3] = ["title", "kind", "period"];

/// One card on the site's events list.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EventPage {
    pub url: String,
    pub title: String,
    pub kind: String,
    pub period: String,
}

/// One tournament a tournament page lists.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Regional {
    pub page_url: String,
    pub region: String,
    pub organizer: String,
    pub date_text: String,
    pub venue: String,
    pub link: String,
    /// Empty when the page says nothing about registration.
    pub registration_note: String,
}

/// One field that changed between what was stored and what was read.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FieldChange {
    pub field: String,
    pub old: String,
    pub new: String,
}

impl FieldChange {
    pub fn new(field: impl Into<String>, old: impl Into<String>, new: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            old: old.into(),
            new: new.into(),
        }
    }
}

/// A value whose named fields are compared to report changes ([`crate::diff::field_changes`]).
pub trait TrackedFields {
    /// Each tracked field's name and value, in reporting order.
    fn tracked_fields(&self) -> Vec<(&'static str, &str)>;
}

impl TrackedFields for Regional {
    fn tracked_fields(&self) -> Vec<(&'static str, &str)> {
        let values = [
            &self.region,
            &self.date_text,
            &self.venue,
            &self.link,
            &self.registration_note,
        ];
        REGIONAL_FIELDS
            .into_iter()
            .zip(values.map(String::as_str))
            .collect()
    }
}

impl TrackedFields for EventPage {
    fn tracked_fields(&self) -> Vec<(&'static str, &str)> {
        let values = [&self.title, &self.kind, &self.period];
        PAGE_FIELDS
            .into_iter()
            .zip(values.map(String::as_str))
            .collect()
    }
}

/// Comparison form: case-folded, single-spaced. Never stored, only compared.
pub fn normalize(value: &str) -> String {
    text::casefold(&text::single_spaced(value))
}

/// Best-effort "City, Country" from a venue address.
///
/// Takes the last two comma-separated parts after dropping postal codes and house numbers (any word with a
/// digit) and the state codes they leave behind ("IN 46225" → nothing). Short parts without digits ("UK") stay.
pub fn city_of(venue: &str) -> String {
    let mut parts = Vec::new();
    for part in venue.split(',') {
        let words: Vec<&str> =
            text::split_whitespace(text::strip(part).trim_end_matches('.')).collect();
        let kept: Vec<&str> = words
            .iter()
            .copied()
            .filter(|word| !word.chars().any(text::is_digit))
            .collect();
        let cleaned = kept.join(" ");
        if !cleaned.is_empty() && (kept.len() == words.len() || cleaned.chars().count() > 2) {
            parts.push(cleaned);
        }
    }
    if parts.is_empty() {
        return text::strip(venue).to_owned();
    }
    parts[parts.len().saturating_sub(2)..].join(", ")
}

/// Kind of the tournaments a page lists, from its title ("Treasure Cup December 2026" → "Treasure Cup").
pub fn tournament_type(page_title: &str) -> &'static str {
    let title = text::casefold(page_title);
    TOURNAMENT_TYPES
        .into_iter()
        .find(|kind| title.contains(&text::casefold(kind)))
        .unwrap_or(OTHER_TOURNAMENT)
}

/// How big an event page's events are, smallest first: held at any local store, only at Official Shops, regional
/// (Regionals, Treasure Cups, Extra Grand Battles), major (Finals, qualifiers, Fests, the Championship itself),
/// convention demos, anything else.
pub const EVENT_LEVELS: [&str; 6] = [
    "store",
    "official_shop",
    "regional",
    "major",
    "convention",
    "other",
];

/// First match wins, over the title and kinds together: "Store Championship" and "Extra Grand Battle for Stores"
/// are store events, "Regionals Season 2 Side Event" is regional though its title says Championship.
const LEVEL_RULES: [(&str, &[&str]); 5] = [
    ("store", &["store", "pirates party", "regularly held"]),
    ("official_shop", &["official shop"]),
    ("convention", &["convention"]),
    (
        "regional",
        &["regional", "treasure cup", "extra grand battle"],
    ),
    ("major", &["finals", "qualifier", "fest", "championship"]),
];

/// Which of [`EVENT_LEVELS`] an event page is, from its title and kinds (the site has no level field).
pub fn event_level(page: &EventPage) -> &'static str {
    let text = text::casefold(&format!("{} {}", page.title, page.kind));
    LEVEL_RULES
        .into_iter()
        .find(|(_, words)| words.iter().any(|word| text.contains(word)))
        .map_or("other", |(level, _)| level)
}
