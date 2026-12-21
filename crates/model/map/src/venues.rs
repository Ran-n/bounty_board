/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:44:01.717450
+ Revised: 	2026/12/21 01:44:01.717450
*/

//! The venues on the Map tab, each with what its pin shows: a tournament venue (the tournaments of one place) or a
//! store (its upcoming events), its one-line label, its tooltip line, its colour's meaning and whether it is the one
//! selected. They are words in the language in use, so they are made again for every frame, never kept.

use crate::places::{VenueWithoutCoordinates, located};
use crate::store_places::{StorePlace, store_label, store_summary};
use bounty_board_check::RegionalView;
use bounty_board_core::geo::Coordinates;
use bounty_board_core::words::{price_label, words};
use bounty_board_i18n::{Moment, format_date, t, tn};
use jiff::civil::Date;

/// Shorter tournament type names where a pin's tooltip is tight.
pub const PIN_TYPE_NAMES: [(&str, &str); 1] = [("Extra Grand Battle", "EGB")];

/// Which venue a pin stands for: a tournament venue by its first tournament's ID, or a store by its TCG+ ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ident {
    Event(i64),
    Store(i64),
}

/// What a pin's colour means when it isn't selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinRole {
    /// A tournament further off than the reminder.
    Accent,
    /// A tournament within the reminder's days.
    Soon,
    /// A tournament that is over.
    Removed,
    /// A store.
    Info,
}

/// One venue on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub ident: Ident,
    pub coordinates: Coordinates,
    /// The pin's one line: the place and its next day.
    pub label: String,
    /// The next day, for the order; `None` when not known yet.
    pub day: Option<Date>,
    /// How many events the venue has.
    pub events: usize,
    pub selected: bool,
    pub role: PinRole,
    /// One tooltip line: the place, what's on, the day.
    pub summary: String,
}

impl Entry {
    pub fn is_store(&self) -> bool {
        matches!(self.ident, Ident::Store(_))
    }
}

/// What decides how the venues look: the day it is, the reminder's days, and what is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marks {
    pub today: Date,
    pub remind_days: i64,
    /// The first tournament of the venue whose panel is open.
    pub selected: Option<i64>,
    /// The store whose panel is open.
    pub selected_store: Option<i64>,
}

/// Every venue: tournament places, then stores.
pub fn entries(
    places: &[Vec<RegionalView>],
    stores: &[StorePlace],
    marks: &Marks,
) -> Result<Vec<Entry>, VenueWithoutCoordinates> {
    let tournaments = places.iter().map(|place| tournament_entry(place, marks));
    let stores = stores.iter().map(|place| store_entry(place, marks));
    tournaments.chain(stores).collect()
}

fn tournament_entry(
    place: &[RegionalView],
    marks: &Marks,
) -> Result<Entry, VenueWithoutCoordinates> {
    let first = &place[0];
    Ok(Entry {
        ident: Ident::Event(first.id),
        coordinates: located(first.coordinates)?,
        label: format!("{} · {}", town(first), day(first)),
        day: first.span.map(|span| span.start),
        events: place.len(),
        selected: marks
            .selected
            .is_some_and(|id| place.iter().any(|view| view.id == id)),
        role: role(first, marks.today, marks.remind_days),
        summary: summary(place),
    })
}

fn store_entry(place: &StorePlace, marks: &Marks) -> Result<Entry, VenueWithoutCoordinates> {
    let first = &place[0].event;
    Ok(Entry {
        ident: Ident::Store(first.store_id),
        coordinates: located(first.coordinates)?,
        label: store_label(place),
        day: Some(first.starts_at.date()),
        events: place.len(),
        selected: marks.selected_store == Some(first.store_id),
        role: PinRole::Info,
        summary: store_summary(place),
    })
}

/// A tournament's colour: grey once it is over, the "soon" colour within the reminder's days, the accent otherwise.
pub fn role(view: &RegionalView, today: Date, remind_days: i64) -> PinRole {
    if view.is_past(today) {
        return PinRole::Removed;
    }
    match view.days_until(today) {
        Some(days) if days <= remind_days => PinRole::Soon,
        _ => PinRole::Accent,
    }
}

/// The town of a tournament's venue: its city up to the first comma.
pub fn town(view: &RegionalView) -> String {
    let city = view.city();
    city.split(',').next().unwrap_or_default().to_owned()
}

/// A tournament's first day as pins show it ("10 OCT"), or "TBA".
pub fn day(view: &RegionalView) -> String {
    view.span.map_or_else(
        || t("map.tba"),
        |span| written(span.start.into(), "day_month").to_uppercase(),
    )
}

/// A tournament venue's tooltip line: its town, its types, its first day, then the entry price or how many events.
pub fn summary(place: &[RegionalView]) -> String {
    let first = &place[0];
    let mut kinds: Vec<&str> = Vec::new();
    for view in place {
        let kind = short_type(&view.tournament);
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    let mut parts = vec![town(first), words().listed_and(&kinds), day(first)];
    if place.len() > 1 {
        parts.push(tn("count.events", count(place.len()), &[]));
    } else if let Some(price) = price_label(first.price.as_ref()) {
        parts.push(price);
    }
    parts.join(" · ")
}

fn short_type(kind: &str) -> &str {
    let short = PIN_TYPE_NAMES.iter().find(|(long, _)| *long == kind);
    short.map_or(kind, |(_, short)| short)
}

/// A count for a plural text.
pub(crate) fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// `moment` in `style`; its plain form, and an error logged, when the language can't write it.
pub(crate) fn written(moment: Moment, style: &str) -> String {
    format_date(moment, style).unwrap_or_else(|error| {
        tracing::error!(target: crate::TARGET, "a date can't be shown in {style}: {error}");
        plain(moment)
    })
}

/// `moment` as ISO 8601 writes it.
pub(crate) fn plain(moment: Moment) -> String {
    match moment {
        Moment::Date(day) => day.to_string(),
        Moment::DateTime(at) => at.to_string(),
    }
}
