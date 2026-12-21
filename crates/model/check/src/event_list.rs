/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:46:01.472751
+ Revised: 	2026/12/20 14:46:01.472751
*/

//! What the All events tab shows: the event pages its filters let through, in the order picked, and what each card says
//! (the Python app's `ui/views/events.py`, without the drawing).

use crate::card_rows::{CardBadge, recent_badges};
use crate::list_controls::ListOrder;
use crate::recency::Recency;
use bounty_board_core::events::{EVENT_LEVELS, event_level};
use bounty_board_core::option_filter::OptionFilter;
use bounty_board_core::period::{Period, parse_period};
use bounty_board_core::text::{casefold, strip};
use bounty_board_core::tracking::TrackedPage;
use bounty_board_settings::view_state::{EVENT_ORDERS, EventFilters};
use jiff::Timestamp;
use jiff::civil::Date;
use std::cmp::Reverse;

/// The titled groups of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventGroup {
    RecentlyPublished,
    ComingUp,
    OnNow,
    Over,
    NoDate,
    Removed,
}

impl EventGroup {
    /// The catalog key of its title.
    pub fn key(self) -> &'static str {
        match self {
            Self::RecentlyPublished => "events.recently_published",
            Self::ComingUp => "events.coming_up",
            Self::OnNow => "events.on_now",
            Self::Over => "events.over",
            Self::NoDate => "events.no_date",
            Self::Removed => "events.removed",
        }
    }
}

/// What the tab filters and orders by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventList {
    pub query: String,
    pub show_removed: bool,
    pub order: ListOrder,
    pub levels: OptionFilter,
}

impl EventList {
    /// As it was left.
    pub fn new(saved: &EventFilters) -> Self {
        Self {
            query: saved.query.clone(),
            show_removed: saved.show_removed,
            order: ListOrder::new(EVENT_ORDERS, &saved.order),
            levels: OptionFilter::new(saved.levels.as_deref()),
        }
    }

    /// What to remember.
    pub fn saved(&self) -> EventFilters {
        EventFilters {
            query: self.query.clone(),
            show_removed: self.show_removed,
            order: self.order.current().to_owned(),
            levels: self.levels.saved(),
        }
    }

    /// Offer the levels `pages` have, the smallest events first.
    pub fn offer_levels_of(&mut self, pages: &[TrackedPage]) {
        let present = |level: &&str| pages.iter().any(|p| event_level(&p.page) == *level);
        let levels = EVENT_LEVELS.iter().filter(|level| present(level));
        self.levels
            .set_options(levels.map(|level| (*level).to_owned()).collect());
    }

    /// The event pages shown, as titled groups in the order picked; removed ones last, latest gone first.
    pub fn groups(
        &self,
        pages: &[TrackedPage],
        today: Date,
    ) -> Vec<(EventGroup, Vec<TrackedPage>)> {
        let needle = casefold(strip(&self.query));
        let shown = pages.iter().filter(|p| self.keeps(p, &needle)).cloned();
        let (mut gone, mut listed): (Vec<_>, Vec<_>) = shown.partition(|p| p.removed_at.is_some());
        gone.sort_by_key(|p| Reverse(p.removed_at));
        let mut groups = if self.order.current() == EVENT_ORDERS[1] {
            // Stable: pages first seen together keep the order the site lists them in.
            listed.sort_by_key(|p| Reverse(p.first_seen));
            vec![(EventGroup::RecentlyPublished, listed)]
        } else {
            by_date(listed, today)
        };
        groups.push((EventGroup::Removed, gone));
        groups.retain(|(_, pages)| !pages.is_empty());
        groups
    }

    fn keeps(&self, tracked: &TrackedPage, needle: &str) -> bool {
        let page = &tracked.page;
        let searched = || {
            let text = format!("{} {} {}", page.title, page.kind, page.period);
            casefold(&text).contains(needle)
        };
        (self.show_removed || tracked.removed_at.is_none())
            && self.levels.shows(event_level(page))
            && (needle.is_empty() || searched())
    }
}

/// Coming up (soonest first), on now (ending soonest first, open-ended last), over (latest first), no date.
fn by_date(pages: Vec<TrackedPage>, today: Date) -> Vec<(EventGroup, Vec<TrackedPage>)> {
    let (mut coming, mut on_now, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut undated = Vec::new();
    for page in pages {
        match parse_period(&page.page.period) {
            None => undated.push(page),
            Some(period) if period.start > today => coming.push((period, page)),
            Some(period) if period.has_ended(today) => over.push((period, page)),
            Some(period) => on_now.push((period, page)),
        }
    }
    coming.sort_by_key(|(period, _)| period.start);
    on_now.sort_by_key(|(period, _)| (end_of(period), period.start));
    over.sort_by_key(|(period, _)| Reverse(end_of(period)));
    let pages = |dated: Vec<(Period, TrackedPage)>| dated.into_iter().map(|(_, page)| page);
    vec![
        (EventGroup::ComingUp, pages(coming).collect()),
        (EventGroup::OnNow, pages(on_now).collect()),
        (EventGroup::Over, pages(over).collect()),
        (EventGroup::NoDate, undated),
    ]
}

/// Open-ended periods sort as ending last.
fn end_of(period: &Period) -> Date {
    period.end.unwrap_or(Date::MAX)
}

impl Recency for TrackedPage {
    fn first_seen(&self) -> Timestamp {
        self.first_seen
    }

    fn last_changed_at(&self) -> Option<Timestamp> {
        self.last_changed_at
    }
}

/// A card's badges: REMOVED, NEW and CHANGED while they hold, then each kind of event the page names.
pub fn event_badges(tracked: &TrackedPage, now: Timestamp) -> Vec<CardBadge> {
    let removed = tracked.removed_at.map(CardBadge::Removed);
    let kinds = tracked.page.kind.split(',').map(strip);
    let kinds = kinds.filter(|kind| !kind.is_empty());
    removed
        .into_iter()
        .chain(recent_badges(tracked, now))
        .chain(kinds.map(|kind| CardBadge::Other(kind.to_owned())))
        .collect()
}
