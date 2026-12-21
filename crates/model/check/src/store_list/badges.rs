/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:34.623755
+ Revised: 	2026/12/21 02:15:34.623755
*/

//! The badges of the Stores tab: a card's, before and after those of its TCG+ page, and a store's facts.

use super::{StoreSummary, StoreWords};
use crate::board::StoreEventView;
use crate::recency::Recency;
use bounty_board_stores::StoreEvent;
use jiff::Timestamp;
use jiff::civil::Date;

/// What a badge means, for its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    New,
    Changed,
    Info,
    Soon,
    Removed,
}

/// A badge: its words, its colour and the words under the pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub text: String,
    pub look: Look,
    pub hint: Option<String>,
}

impl Label {
    fn new(text: String, look: Look) -> Self {
        Self {
            text,
            look,
            hint: None,
        }
    }

    fn hinted(mut self, hint: String) -> Self {
        self.hint = Some(hint);
        self
    }
}

impl StoreWords<'_> {
    /// The badge of an event's type.
    pub fn kind_badge(&self, kind: &str) -> Label {
        Label::new(self.kind(kind), Look::Plain).hinted(self.t("badge.event_type"))
    }

    /// How far from home, when it is known.
    pub fn distance_badge(&self, km: Option<f64>) -> Option<Label> {
        let distance = self.words().distance(km)?;
        Some(Label::new(distance, Look::Plain).hinted(self.t("badge.distance")))
    }

    /// The badges of a card before the fee, players and lottery ones: removed, cancelled, new, changed, how soon,
    /// the registration opening and the type. `remind_days` ahead an event is soon.
    pub fn lead_badges(
        &self,
        view: &StoreEventView,
        (now, today): (Timestamp, Date),
        remind_days: i64,
    ) -> Vec<Label> {
        let (event, words) = (&view.event, self.words());
        let dated = |key: &str, when: Timestamp| {
            let when = words.local_stamp(when);
            self.tr.t(key, &[("when", &when)])
        };
        let removed = view.removed_at.map(|when| {
            Label::new(self.t("badge.removed"), Look::Removed)
                .hinted(dated("badge.gone_from_tcg_plus", when))
        });
        let cancelled = event
            .cancelled
            .then(|| Label::new(self.t("badge.cancelled"), Look::Removed));
        let new = view.is_new(now).then(|| {
            Label::new(self.t("badge.new"), Look::New)
                .hinted(dated("badge.first_seen", view.first_seen))
        });
        let changed = view.last_changed_at.filter(|_| view.is_changed(now));
        let changed = changed.map(|when| {
            Label::new(self.t("badge.changed"), Look::Changed)
                .hinted(dated("badge.changed_at", when))
        });
        let upcoming = !view.is_past(now);
        let soon = upcoming
            .then(|| self.countdown(view.days_until(today), remind_days))
            .flatten();
        let opening = upcoming.then(|| self.opening(event, now)).flatten();
        [removed, cancelled, new, changed, soon, opening]
            .into_iter()
            .flatten()
            .chain([self.kind_badge(&event.kind())])
            .collect()
    }

    fn countdown(&self, days: i64, remind_days: i64) -> Option<Label> {
        let text = self.words().countdown(Some(days))?;
        let look = if days <= remind_days {
            Look::Soon
        } else {
            Look::Plain
        };
        Some(Label::new(text, look))
    }

    /// When registration opens, or opened, on this PC's clock.
    fn opening(&self, event: &StoreEvent, now: Timestamp) -> Option<Label> {
        let opens = event.registration_opens_at?;
        let when = self.written(self.zone.to_datetime(opens).into(), "day_month_time");
        let key = if opens <= now {
            "badge.registration_opened"
        } else {
            "badge.registration_opens"
        };
        Some(Label::new(self.tr.t(key, &[("when", &when)]), Look::Info))
    }

    /// What a store's page says of it in badges: its events to come and over, how far it is, and its types.
    pub fn store_facts(&self, summary: &StoreSummary) -> Vec<Label> {
        let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
        let upcoming = self
            .tr
            .tn("stores.upcoming_count", count(summary.upcoming), &[]);
        let past = (summary.past > 0).then(|| {
            let text = self.tr.tn("stores.past_count", count(summary.past), &[]);
            Label::new(text, Look::Plain)
        });
        let kinds = summary.kinds.iter().map(|kind| self.kind_badge(kind));
        [Some(Label::new(upcoming, Look::Info)), past]
            .into_iter()
            .chain([self.distance_badge(summary.distance_km)])
            .flatten()
            .chain(kinds)
            .collect()
    }
}
