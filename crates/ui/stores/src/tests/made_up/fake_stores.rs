/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:31.971295
+ Revised: 	2026/12/21 02:15:31.971295
*/

//! The board's store events as the tab reads them: what a search found, filtered by the radius, with the favourites of
//! the settings; searching again is only noted, and ends when a test says so.

use crate::StoresData;
use bounty_board_check::{StoreEventView, board::DatedChange};
use bounty_board_core::{store::StoreError, testing::start};
use bounty_board_settings::{
    Settings, SettingsLocked, SettingsRepository, home_of, testing::FakeSettings,
};
use bounty_board_stores::{StoreEvent, distance_from};
use jiff::{SignedDuration, Timestamp};
use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What TCG+ was found to have, as the board keeps it.
#[derive(Clone)]
pub struct Stored {
    pub event: StoreEvent,
    pub first_seen: Timestamp,
    pub removed_at: Option<Timestamp>,
    pub changes: Vec<DatedChange>,
}

impl Stored {
    pub fn new(event: StoreEvent) -> Self {
        Self {
            event,
            first_seen: start(),
            removed_at: None,
            changes: Vec::new(),
        }
    }

    /// Seen a month before the clock's start: neither new nor changed.
    pub fn long_known(mut self) -> Self {
        self.first_seen = start() - SignedDuration::from_hours(24 * 30);
        self
    }
}

/// The store events the board would list; a read on the thread the window runs on fails the test.
pub struct FakeStores {
    stored: Mutex<Vec<Stored>>,
    settings: Arc<FakeSettings>,
    /// The radius the last search reached; `None` before the first.
    searched: Mutex<Option<i64>>,
    /// The radii asked for by "search again".
    pub searches: Mutex<Vec<i64>>,
    searching: AtomicBool,
    pub refuse_favourites: AtomicBool,
    /// What the next search finds at once, if it ends at once.
    found_next: Mutex<Option<Vec<Stored>>>,
    window: thread::ThreadId,
}

impl FakeStores {
    pub(super) fn new(settings: &Arc<FakeSettings>) -> Self {
        Self {
            stored: Mutex::default(),
            settings: Arc::clone(settings),
            searched: Mutex::default(),
            searches: Mutex::default(),
            searching: AtomicBool::new(false),
            refuse_favourites: AtomicBool::new(false),
            found_next: Mutex::default(),
            window: thread::current().id(),
        }
    }

    /// TCG+ was searched as far as `radius_km` and these were found.
    pub fn found(&self, radius_km: i64, stored: Vec<Stored>) {
        *locked(&self.stored) = stored;
        *locked(&self.searched) = Some(radius_km);
        self.searching.store(false, Ordering::Relaxed);
    }

    /// A search asked for ends, finding these too.
    pub fn search_ends(&self, more: Vec<Stored>) {
        let radius = locked(&self.searches).last().copied();
        let mut all = locked(&self.stored).clone();
        all.extend(more);
        self.found(radius.expect("a search asked for"), all);
    }

    /// The next search ends as soon as it is asked for, finding these too.
    pub fn finds_when_searched(&self, more: Vec<Stored>) {
        *locked(&self.found_next) = Some(more);
    }

    /// A search is under way, and never ends.
    pub fn search_under_way(&self) {
        self.searching.store(true, Ordering::Relaxed);
    }

    pub fn searches(&self) -> Vec<i64> {
        locked(&self.searches).clone()
    }

    fn view(&self, stored: &Stored, settings: &Settings) -> StoreEventView {
        let favourites = &settings.stores.favourite_stores;
        StoreEventView {
            distance_km: distance_from(home_of(settings), &stored.event),
            favourite: favourites.contains(&stored.event.store_id),
            first_seen: stored.first_seen,
            removed_at: stored.removed_at,
            last_changed_at: stored.changes.first().map(|(at, _)| *at),
            event: stored.event.clone(),
        }
    }
}

impl StoresData for FakeStores {
    fn store_events(&self, radius_km: i64) -> Result<Vec<StoreEventView>, StoreError> {
        assert_ne!(thread::current().id(), self.window, "read on the UI thread");
        let settings = self.settings.current();
        let stored = locked(&self.stored).clone();
        let views = stored.iter().map(|stored| self.view(stored, &settings));
        #[expect(
            clippy::cast_precision_loss,
            reason = "a radius in km is far below 2^52"
        )]
        let within =
            |view: &StoreEventView| view.distance_km.is_none_or(|km| km <= radius_km as f64);
        let mut views: Vec<StoreEventView> = views.filter(within).collect();
        views.sort_by_key(|view| view.event.starts_at.timestamp());
        Ok(views)
    }

    fn changes(&self, event_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        assert_ne!(thread::current().id(), self.window, "read on the UI thread");
        let stored = locked(&self.stored);
        let found = stored.iter().find(|stored| stored.event.id == event_id);
        Ok(found
            .map(|stored| stored.changes.clone())
            .unwrap_or_default())
    }

    fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked> {
        if self.refuse_favourites.load(Ordering::Relaxed) {
            return Err(SettingsLocked);
        }
        let mut change = |settings: &mut Settings| {
            let chosen = &mut settings.stores.favourite_stores;
            if chosen.contains(&store_id) {
                chosen.retain(|id| *id != store_id);
            } else {
                chosen.push(store_id);
            }
        };
        let now = self.settings.update(&mut change)?;
        Ok(now.stores.favourite_stores.contains(&store_id))
    }

    fn covers(&self, radius_km: i64) -> bool {
        locked(&self.searched).is_some_and(|searched| searched >= radius_km)
    }

    fn search_again(&self) {
        let wanted = self.settings.current().store_search_radius_km();
        locked(&self.searches).push(wanted);
        self.searching.store(true, Ordering::Relaxed);
        let found = locked(&self.found_next).take();
        if let Some(more) = found {
            self.search_ends(more);
        }
    }

    fn searching(&self) -> bool {
        self.searching.load(Ordering::Relaxed)
    }
}
