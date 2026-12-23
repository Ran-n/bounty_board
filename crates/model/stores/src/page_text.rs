/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:14.795198
+ Revised: 	2026/12/20 22:11:07.085669
*/

//! What a store event's card and its open details say (the Python `ui/views/store_details.py` and `store_bits.py`): the
//! players in, where the event stands, the facts that decide whether to go, and everything else TCG+ shows. Nothing
//! here draws.

use crate::TARGET;
use crate::details::{EventStatus, StoreEventDetails};
use crate::fields::{fee_value, shown_value_in};
use crate::page_reads::ReadProblem;
use crate::store_events::StoreEvent;
use bounty_board_core::events::FieldChange;
use bounty_board_core::words::Words;
use bounty_board_i18n::{NeedsTimeOfDay, Translator};
use jiff::{Timestamp, tz::TimeZone};

/// What a badge means, for its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    New,
    Info,
    Soon,
    Removed,
}

/// A small label, and the words under the pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badge {
    pub text: String,
    pub tone: Tone,
    pub hint: Option<String>,
}

impl Badge {
    fn new(text: String, tone: Tone) -> Self {
        Self {
            text,
            tone,
            hint: None,
        }
    }

    fn hinted(mut self, hint: String) -> Self {
        self.hint = Some(hint);
        self
    }
}

/// A fact and its name, or a text under its heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub name: String,
    pub value: String,
}

/// The players in, shown big.
#[derive(Debug, Clone, PartialEq)]
pub struct Entrants {
    pub count: String,
    /// "/ 16"; `None` when the store hides its places.
    pub places: Option<String>,
    /// How much of the places is taken, from 0 to 1.
    pub filled: Option<f32>,
    pub full: bool,
}

/// The first step of the details.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub entrants: Entrants,
    pub badges: Vec<Badge>,
    pub facts: Vec<Fact>,
}

/// The second step: everything else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct More {
    pub facts: Vec<Fact>,
    /// The organiser's conditions, the store's notes and the event's description, under their headings.
    pub texts: Vec<Fact>,
    /// What TCG+ logged, with when.
    pub changes: Vec<(Timestamp, FieldChange)>,
}

/// The words of one language, with moments on one clock.
pub struct PageWords<'a> {
    tr: &'a Translator,
    zone: TimeZone,
}

/// The words in the language in use, on this PC's clock.
pub fn page_words() -> PageWords<'static> {
    PageWords::new(bounty_board_i18n::shared(), TimeZone::system())
}

/// `at` on `zone`'s clock in the language's `style`; as it is stored, and the reason logged, where the language can't
/// write it.
pub fn moment_text(tr: &Translator, zone: &TimeZone, at: Timestamp, style: &str) -> String {
    written_or_stored(tr.format_date(zone.to_datetime(at).into(), style), at)
}

/// `written`, or `at` as it is stored when it couldn't be written (logged).
pub(crate) fn written_or_stored(written: Result<String, NeedsTimeOfDay>, at: Timestamp) -> String {
    written.unwrap_or_else(|error| {
        tracing::error!(target: TARGET, "the moment {at} can't be shown: {error}");
        at.to_string()
    })
}

impl<'a> PageWords<'a> {
    pub fn new(tr: &'a Translator, zone: TimeZone) -> Self {
        Self { tr, zone }
    }

    fn t(&self, key: &str) -> String {
        self.tr.t(key, &[])
    }

    fn at(&self, key: &str, at: Timestamp) -> String {
        let when = moment_text(self.tr, &self.zone, at, "day_month_time");
        self.tr.t(key, &[("when", &when)])
    }

    /// The facts that have a value.
    fn facts<const N: usize>(&self, facts: [(&str, String); N]) -> Vec<Fact> {
        let named = facts.into_iter().filter(|(_, value)| !value.is_empty());
        named
            .map(|(key, value)| Fact {
                name: self.t(key),
                value,
            })
            .collect()
    }

    /// The first step: players in, where the event stands, and the facts that decide whether to go.
    pub fn summary(&self, page: &StoreEventDetails) -> Summary {
        let formats = Words::new(self.tr, self.zone.clone()).listed(&page.formats);
        Summary {
            entrants: entrants(page),
            badges: self.status_badges(page),
            facts: self.facts([
                ("details.entry_method", self.entry_method(page)),
                ("details.registration", self.registration(page)),
                ("details.format", formats),
            ]),
        }
    }

    fn status_badges(&self, page: &StoreEventDetails) -> Vec<Badge> {
        let tone = match page.status {
            EventStatus::Accepting => Tone::New,
            EventStatus::Drawn => Tone::Info,
            EventStatus::Running => Tone::Soon,
            EventStatus::Closed | EventStatus::Finished | EventStatus::Unknown => Tone::Plain,
        };
        let status = (page.status != EventStatus::Unknown).then(|| {
            let key = format!("details.status.{}", page.status.as_str());
            Badge::new(self.t(&key), tone)
        });
        let full = page
            .full
            .then(|| Badge::new(self.t("details.full"), Tone::Removed));
        let left = page.places_left().filter(|left| *left > 0);
        let left =
            left.map(|left| Badge::new(self.tr.tn("details.places_left", left, &[]), Tone::Info));
        [status, full, left].into_iter().flatten().collect()
    }

    fn entry_method(&self, page: &StoreEventDetails) -> String {
        self.t(if page.at_store_only {
            "details.at_store"
        } else if page.lottery {
            "details.lottery"
        } else {
            "details.first_come"
        })
    }

    fn registration(&self, page: &StoreEventDetails) -> String {
        let opens = page
            .registration_opens_at
            .map(|at| self.at("details.opens", at));
        let closes = page
            .registration_closes_at
            .map(|at| self.at("details.closes", at));
        let parts: Vec<String> = [opens, closes].into_iter().flatten().collect();
        parts.join(" · ")
    }

    /// The second step: everything else TCG+ shows but the banner.
    pub fn more(&self, page: &StoreEventDetails) -> More {
        let team = (page.team_size > 1)
            .then(|| self.tr.t("details.team_of", &[("count", &page.team_size)]));
        let identity = page
            .identity_check
            .then(|| self.t("details.identity_needed"));
        let change = |change: &crate::details::LoggedChange| {
            let field = FieldChange {
                field: change.field.clone(),
                old: change.old.clone(),
                new: change.new.clone(),
            };
            (change.at, field)
        };
        More {
            facts: self.facts([
                ("details.team", team.unwrap_or_default()),
                ("details.identity", identity.unwrap_or_default()),
                ("details.phone", page.phone.clone()),
            ]),
            texts: self.facts([
                ("details.conditions", page.conditions.clone()),
                ("details.notes", page.notes.clone()),
                ("details.about", page.description.clone()),
            ]),
            changes: page.changes.iter().map(change).collect(),
        }
    }

    /// When the page was read; nothing for one without a time, which has nothing to say.
    pub fn read_at(&self, page: &StoreEventDetails) -> Option<String> {
        page.read_at.map(|at| self.at("details.read_at", at))
    }

    /// Why the details could not be read.
    pub fn failed(&self, problem: &ReadProblem) -> String {
        let error = problem.text_in(self.tr);
        self.tr.t("details.failed", &[("error", &error)])
    }

    /// The entry fee, players or places, and lottery badges of one store event.
    ///
    /// With its TCG+ page read, the places badge says how many players are in out of them ("7 / 16 players"), red once
    /// the event is full; until then, or when the page couldn't be read (the `problem`, in the hint), the places alone.
    pub fn card_badges(
        &self,
        event: &StoreEvent,
        page: Option<&StoreEventDetails>,
        problem: Option<&ReadProblem>,
    ) -> Vec<Badge> {
        let players = match page {
            Some(page) => Some(self.players_badge(page)),
            None => event
                .capacity
                .map(|places| self.places_badge(places, problem)),
        };
        let lottery = event.lottery.then(|| {
            Badge::new(self.t("badge.lottery"), Tone::Info).hinted(self.t("badge.lottery_tip"))
        });
        [self.fee_badge(event), players, lottery]
            .into_iter()
            .flatten()
            .collect()
    }

    fn fee_badge(&self, event: &StoreEvent) -> Option<Badge> {
        let fee = event.entry_fee.as_ref()?;
        let shown = shown_value_in(self.tr, "entry_fee", &fee_value(fee));
        let text = if fee.amount_minor == 0 {
            shown
        } else {
            self.tr.t("badge.entry", &[("price", &shown)])
        };
        Some(Badge::new(text, Tone::Plain).hinted(self.t("badge.entry_fee")))
    }

    fn places_badge(&self, places: i64, problem: Option<&ReadProblem>) -> Badge {
        let hint = problem.map_or_else(
            || self.t("badge.max_players"),
            |problem| {
                let error = problem.text_in(self.tr);
                self.tr.t("badge.players_failed", &[("error", &error)])
            },
        );
        Badge::new(
            self.tr.t("badge.places", &[("count", &places)]),
            Tone::Plain,
        )
        .hinted(hint)
    }

    fn players_badge(&self, page: &StoreEventDetails) -> Badge {
        let count = page.applicants;
        let text = match page.capacity {
            Some(capacity) => self.tr.t(
                "badge.players_of",
                &[("count", &count), ("capacity", &capacity)],
            ),
            None => self.tr.tn("badge.players", count, &[]),
        };
        let tone = if page.full {
            Tone::Removed
        } else {
            Tone::Plain
        };
        Badge {
            hint: page.read_at.map(|at| self.at("badge.players_tip", at)),
            ..Badge::new(text, tone)
        }
    }
}

fn entrants(page: &StoreEventDetails) -> Entrants {
    Entrants {
        count: page.applicants.to_string(),
        places: page.capacity.map(|capacity| format!("/ {capacity}")),
        filled: page
            .capacity
            .map(|capacity| filled(page.applicants, capacity)),
        full: page.full,
    }
}

/// How much of `capacity` is taken, never past all of it. No places at all are all taken.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a share of a bar some 240 pixels wide"
)]
fn filled(applicants: i64, capacity: i64) -> f32 {
    if capacity <= 0 {
        return 1.0;
    }
    (applicants as f64 / capacity as f64).clamp(0.0, 1.0) as f32
}
