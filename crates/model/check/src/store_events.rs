/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.087964
+ Revised: 	2026/12/23 15:00:14.172199
*/

//! Use case: keep the store events near home up to date, and say which of them are worth an alert.
//!
//! Every check searches Bandai TCG+ around the home location for the next [`SEARCH_DAYS`] days and diffs the
//! result against what is stored, by TCG+ ID.
//!
//! An event seen for the first time only counts as *new* when the store listed it after the previous search.
//! Events that merely came into range (first search, a bigger radius, a new home) are stored quietly instead of
//! arriving as a burst of alerts.
//!
//! Alerts go out for the event types picked in settings, at favourite stores and within the alert radius.
//! Reminders and registration openings are clock-driven ([`StoreWatch::due_alerts`]), sent once per start time /
//! opening time, like the Regional ones. With "entered only" on, reminders go out just for the events a player
//! signed in to TCG+ is entered in ([`EntryBook`]).
//!
//! The search covers the wider of the radius in settings and the one picked on the Stores tab;
//! [`StoreWatch::covers`] says whether the last search reached a radius, so widening the tab's can search again
//! straight away (the scheduler's `trigger_stores_check`).

pub(crate) mod alerts;

use crate::problem::Problem;
use crate::products::locked;
use crate::source_update::{SourceRefresh, SourceUpdate};
use bounty_board_alerts::{Alert, DueAlerts, Notifications};
use bounty_board_core::clock::{Clock, local_date};
use bounty_board_core::failures::Source;
use bounty_board_core::geo::Coordinates;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_entries::StoreEntries;
use bounty_board_i18n::Translator;
use bounty_board_players::Players;
use bounty_board_settings::{Settings, SettingsLocked, SettingsRepository, home_of};
use bounty_board_stores::{
    StoreEvent, StoreEventSource, StoreEvents, StoreListing, StoreSearch, diff_store_events,
    distance_from,
};
use jiff::{SignedDuration, Timestamp, ToSpan};
use std::sync::{Arc, Mutex};

const TARGET: &str = "bounty_board::store_events";

/// Days ahead the store events are searched.
pub const SEARCH_DAYS: i64 = 60;
/// Clock skew allowed between TCG+'s "listed at" and our last search.
pub const LISTED_SLACK: SignedDuration = SignedDuration::from_hours(1);

/// Port: whether a player signed in to TCG+ is entered in an event (the store entries).
pub trait EntryBook: Send + Sync {
    fn entered_by_anyone(&self, event_id: i64) -> bool;
}

impl<F> EntryBook for StoreEntries<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents,
{
    fn entered_by_anyone(&self, event_id: i64) -> bool {
        StoreEntries::entered_by_anyone(self, event_id)
    }
}

/// What the store events use case is built from.
pub struct StoreParts {
    pub source: Arc<dyn StoreEventSource>,
    pub settings: Arc<dyn SettingsRepository>,
    pub clock: Arc<dyn Clock>,
    pub entries: Arc<dyn EntryBook>,
}

/// The store events near home (Python's `StoreEvents`).
pub struct StoreWatch<F> {
    uow: F,
    parts: StoreParts,
    translator: &'static Translator,
    /// Home and radius of the last complete search this run; `None` until one succeeds. A cut-short search
    /// doesn't count: it can't vouch for the area, so the Stores tab asks again.
    searched: Mutex<Option<(Coordinates, i64)>>,
}

/// One search's area: around `origin`, within `radius` km, starting by `last_day`, read at `now`.
struct Area {
    origin: Coordinates,
    radius: i64,
    last_day: jiff::civil::Date,
    now: Timestamp,
}

impl Area {
    fn in_range(&self, event: &StoreEvent) -> bool {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a radius in km is far below 2^52"
        )]
        let radius = self.radius as f64;
        distance_from(Some(self.origin), event).is_none_or(|km| km <= radius)
    }

    /// Should still be listed: not started yet, inside the searched area and window.
    fn expected(&self, event: &StoreEvent) -> bool {
        self.now < event.starts_at.timestamp()
            && event.starts_at.date() <= self.last_day
            && self.in_range(event)
    }
}

impl<F> StoreWatch<F>
where
    F: UnitOfWorkFactory,
    F::Work: StoreEvents + Notifications,
{
    pub fn new(uow: F, parts: StoreParts) -> Self {
        Self {
            uow,
            parts,
            translator: bounty_board_i18n::shared(),
            searched: Mutex::new(None),
        }
    }

    /// The same use case, writing in `translator`'s language.
    pub fn with_translator(self, translator: &'static Translator) -> Self {
        Self { translator, ..self }
    }

    /// Whether the last search this run reached `radius_km` around the current home.
    pub fn covers(&self, radius_km: i64) -> bool {
        let origin = home_of(&self.parts.settings.current());
        locked(&self.searched)
            .is_some_and(|(home, radius)| Some(home) == origin && radius >= radius_km)
    }

    /// Searches around home, stores what it found and says which alerts it raises.
    pub fn search(&self) -> Result<SourceUpdate, StoreError> {
        let (settings, now) = (self.parts.settings.current(), self.parts.clock.now());
        if !settings.stores.enabled {
            tracing::debug!(target: TARGET, "store events are turned off");
            return Ok(SourceUpdate::default());
        }
        let Some(origin) = home_of(&settings) else {
            tracing::info!(target: TARGET, "store events skipped: no home location set");
            return Ok(SourceUpdate::default());
        };
        let today = local_date(now);
        let area = Area {
            origin,
            radius: settings.store_search_radius_km(),
            last_day: today.saturating_add(SEARCH_DAYS.days()),
            now,
        };
        let search = StoreSearch {
            centre: origin,
            radius_km: area.radius,
            first_day: today,
            last_day: area.last_day,
        };
        let listing = match self.parts.source.search(&search) {
            Ok(listing) => listing,
            Err(error) => {
                tracing::warn!(target: TARGET, "store event search failed: {error}");
                let problem = Problem::new(error, Source::TcgPlus)
                    .within("failure.store_events")
                    .in_words_of(self.translator);
                return Ok(SourceUpdate::problem(problem));
            }
        };
        self.note_coverage(&listing, &area);
        self.store(&settings, &listing, &area)
    }

    fn note_coverage(&self, listing: &StoreListing, area: &Area) {
        if listing.complete {
            *locked(&self.searched) = Some((area.origin, area.radius));
        } else {
            tracing::warn!(
                target: TARGET,
                "store event search was cut short: {} km around home not marked as covered",
                area.radius
            );
        }
    }

    /// Stores the search's events within range and makes the alerts their changes raise.
    fn store(
        &self,
        settings: &Settings,
        listing: &StoreListing,
        area: &Area,
    ) -> Result<SourceUpdate, StoreError> {
        let fetched: Vec<StoreEvent> = listing
            .events
            .iter()
            .filter(|e| area.in_range(e))
            .cloned()
            .collect();
        let mut work = self.uow.begin()?;
        let stored = work.store_events().stored()?;
        let previous_sync = work.store_events().last_sync()?.map(|at| at.min(area.now));
        let expected = |e: &StoreEvent| listing.complete && area.expected(e);
        let diff = diff_store_events(&stored, &fetched, expected);
        work.store_events().apply_diff(&diff, area.now)?;
        work.commit()?;
        tracing::info!(
            target: TARGET,
            "store events: {} within {} km of home ({} new, {} changed, {} gone)",
            fetched.len(),
            area.radius,
            diff.added.len(),
            diff.changed().len(),
            diff.removed.len()
        );
        let read = alerts::SearchRead {
            settings,
            origin: area.origin,
            previous_sync,
            stored: &stored,
            diff: &diff,
        };
        let problem = (!listing.complete).then(|| {
            Problem::said_by("failure.store_events_truncated", Source::TcgPlus)
                .in_words_of(self.translator)
        });
        Ok(SourceUpdate {
            alerts: read.alerts(self.translator),
            found: i64::try_from(fetched.len()).unwrap_or(i64::MAX),
            problem,
        })
    }

    /// Marks or unmarks a favourite store; whether it is one now.
    pub fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked> {
        let mut change = |s: &mut Settings| {
            let chosen = &mut s.stores.favourite_stores;
            if chosen.contains(&store_id) {
                chosen.retain(|id| *id != store_id);
            } else {
                chosen.push(store_id);
            }
        };
        let settings = self.parts.settings.update(&mut change)?;
        let favourite = settings.stores.favourite_stores.contains(&store_id);
        let done = if favourite {
            "added to"
        } else {
            "removed from"
        };
        tracing::info!(target: TARGET, "a store {done} favourites");
        Ok(favourite)
    }

    /// Reminders and registration openings that are due now.
    pub fn due_alerts(&self) -> Result<Vec<Alert>, StoreError> {
        let (settings, now) = (self.parts.settings.current(), self.parts.clock.now());
        if !settings.stores.enabled {
            return Ok(Vec::new());
        }
        let mut work = self.uow.begin()?;
        let look = alerts::DueLook {
            settings: &settings,
            origin: home_of(&settings),
            now,
            entries: self.parts.entries.as_ref(),
            translator: self.translator,
        };
        let due = look.due(&mut work)?;
        if !due.is_empty() {
            tracing::info!(target: TARGET, "{} store event alert(s) due", due.len());
        }
        Ok(due)
    }
}

impl<F> SourceRefresh for StoreWatch<F>
where
    F: UnitOfWorkFactory,
    F::Work: StoreEvents + Notifications,
{
    fn update(&self) -> Result<SourceUpdate, StoreError> {
        self.search()
    }
}

impl<F> DueAlerts for StoreWatch<F>
where
    F: UnitOfWorkFactory,
    F::Work: StoreEvents + Notifications,
{
    fn due(&self) -> Result<Vec<Alert>, StoreError> {
        self.due_alerts()
    }
}
