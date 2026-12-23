/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:06.496245
+ Revised: 	2026/12/21 03:07:57.823691
*/

//! Filtering and grouping of tournaments for display. Pure functions.

use crate::board::RegionalView;
use bounty_board_core::text::{casefold, strip};
use bounty_board_i18n::Translator;
use jiff::civil::Date;
use std::collections::BTreeSet;

const TARGET: &str = "bounty_board::board";

/// What the Tournaments tab shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegionalFilter {
    /// Regions to show; empty means all.
    pub regions: BTreeSet<String>,
    pub query: String,
    /// Tournament types to show (Regional, Treasure Cup, ...); empty means all.
    pub types: BTreeSet<String>,
    pub show_past: bool,
    pub show_removed: bool,
    /// Only venues this close to home; `None` or 0 disables the limit (and keeps unlocated venues).
    pub max_distance_km: Option<i64>,
    /// Only tournaments one of these players is going to; `None` disables the limit.
    pub going: Option<BTreeSet<i64>>,
}

impl RegionalFilter {
    fn keeps(&self, v: &RegionalView, today: Date, needle: &str) -> bool {
        let r = &v.regional;
        let too_far = |km: i64| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a distance in km is far below 2^52"
            )]
            let km = km as f64;
            v.distance_km.is_none_or(|d| d > km)
        };
        let searched = || {
            let text = format!(
                "{} {} {} {} {}",
                v.tournament, r.region, r.organizer, r.venue, r.date_text
            );
            casefold(&text).contains(needle)
        };
        (self.regions.is_empty() || self.regions.contains(&r.region))
            && (self.types.is_empty() || self.types.contains(&v.tournament))
            && (self.show_past || !v.is_past(today))
            && (self.show_removed || v.removed_at.is_none())
            && !self
                .max_distance_km
                .filter(|km| *km != 0)
                .is_some_and(too_far)
            && self
                .going
                .as_ref()
                .is_none_or(|going| !v.going.is_disjoint(going))
            && (needle.is_empty() || searched())
    }
}

/// The views `filter` keeps, dated ones by first day then undated ones, each by ID.
pub fn filter_regionals(
    views: &[RegionalView],
    filter: &RegionalFilter,
    today: Date,
) -> Vec<RegionalView> {
    let needle = casefold(strip(&filter.query));
    let mut kept: Vec<RegionalView> = views
        .iter()
        .filter(|v| filter.keeps(v, today, &needle))
        .cloned()
        .collect();
    kept.sort_by_key(sort_key);
    kept
}

/// Consecutive month groups, labelled like "November 2026" in the language in use; undated events last.
pub fn group_by_month(views: &[RegionalView]) -> Vec<(String, Vec<RegionalView>)> {
    group_by_month_in(bounty_board_i18n::shared(), views)
}

/// [`group_by_month`] labelled in `translator`'s language.
pub fn group_by_month_in(
    translator: &Translator,
    views: &[RegionalView],
) -> Vec<(String, Vec<RegionalView>)> {
    let mut sorted = views.to_vec();
    sorted.sort_by_key(sort_key);
    let mut groups: Vec<(Month, String, Vec<RegionalView>)> = Vec::new();
    for view in sorted {
        let month = month_of(&view);
        match groups.last_mut() {
            Some((last, _, items)) if *last == month => items.push(view),
            _ => groups.push((month, month_label(translator, &view), vec![view])),
        }
    }
    groups
        .into_iter()
        .map(|(_, label, items)| (label, items))
        .collect()
}

/// A line of the Tournaments tab's list, by the place in `shown` of the tournament it is about: the title of its month,
/// over the first of them, or its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonthRow {
    Title(usize),
    Card(usize),
}

/// The lines of [`group_by_month`]'s groups: a title before each month's first tournament (undated ones last, under one
/// title of their own), then their cards. `shown` is in order of date, as [`filter_regionals`] gives it.
pub fn month_rows(shown: &[RegionalView]) -> Vec<MonthRow> {
    let mut rows = Vec::with_capacity(shown.len() + 4);
    let mut month = None;
    for (at, view) in shown.iter().enumerate() {
        let this = Some(month_of(view));
        if this != month {
            rows.push(MonthRow::Title(at));
            month = this;
        }
        rows.push(MonthRow::Card(at));
    }
    rows
}

/// The title of the month `view` is in ("November 2026"), or of the undated ones, in the language in use.
pub fn month_title(view: &RegionalView) -> String {
    month_label(bounty_board_i18n::shared(), view)
}

/// The year and month a tournament starts in; `None` while it is undated.
type Month = Option<(i16, i8)>;

/// [`Month`] of `v`.
fn month_of(v: &RegionalView) -> Month {
    v.span.map(|span| (span.start.year(), span.start.month()))
}

fn sort_key(v: &RegionalView) -> (u8, Date, i64) {
    v.span
        .map_or((1, Date::MAX, v.id), |span| (0, span.start, v.id))
}

fn month_label(translator: &Translator, v: &RegionalView) -> String {
    let Some(span) = v.span else {
        return undated_label_in(translator);
    };
    translator
        .format_date(span.start.into(), "month_year")
        .unwrap_or_else(|error| {
            tracing::error!(target: TARGET, "no month label for {}: {error}", span.start);
            span.start.strftime("%B %Y").to_string()
        })
}

/// Heading of the group of tournaments without a date yet.
pub fn undated_label() -> String {
    undated_label_in(bounty_board_i18n::shared())
}

/// [`undated_label`] in `translator`'s language.
pub fn undated_label_in(translator: &Translator) -> String {
    translator.t("board.undated", &[])
}

/// Located views grouped by venue position (to about 10 m), in input order; unlocated ones are left out.
pub fn group_by_place(views: &[RegionalView]) -> Vec<Vec<RegionalView>> {
    let mut keys: Vec<(String, String)> = Vec::new();
    let mut groups: Vec<Vec<RegionalView>> = Vec::new();
    for view in views {
        let Some(place) = view.coordinates else {
            continue;
        };
        let key = (rounded(place.latitude), rounded(place.longitude));
        match keys.iter().position(|k| *k == key) {
            Some(at) => groups[at].push(view.clone()),
            None => {
                keys.push(key);
                groups.push(vec![view.clone()]);
            }
        }
    }
    groups
}

/// The value to four decimals, as Python's `round(value, 4)` compares (the exact value rounded, ties to even).
fn rounded(value: f64) -> String {
    let text = format!("{value:.4}");
    if text == "-0.0000" {
        "0.0000".to_owned()
    } else {
        text
    }
}
