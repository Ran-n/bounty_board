/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:10.168799
+ Revised: 	2026/12/19 22:51:10.168799
*/

//! Everything the app keeps, in memory, and transactions over it (the part of Python's `wired` world that was a
//! migrated SQLite file): each work starts from a copy of the state and writes it back on commit, one work at a
//! time (a second waits, as SQLite's writer lock makes it), so side-by-side lookups never lose each other's
//! writes. A work begun on a thread that already holds one is a bug in the code under test, and panics.

use bounty_board_alerts::testing::MemoryNotificationLog;
use bounty_board_alerts::{NotificationLog, Notifications};
use bounty_board_core::store::{
    DataCounts, RunLog, RunOutcome, RunRecord, Runs, Stats, StatsStore, StoreError, UnitOfWork,
    UnitOfWorkFactory,
};
use bounty_board_events::testing::{MemoryEventStore, MemoryPrizeStore};
use bounty_board_events::{EventStore, Events, PrizeStore, Prizes};
use bounty_board_players::testing::MemoryPlayers;
use bounty_board_players::{Attendance, AttendanceStore, PlayerStore, Players};
use bounty_board_products::testing::{MemoryProductStore, MemoryTicketPriceStore};
use bounty_board_products::{Prices, ProductStore, Products, TicketPriceStore};
use bounty_board_stores::testing::memory::{MemoryStoreEvents, MemoryVenues};
use bounty_board_stores::{StoreEventStore, StoreEvents, TournamentVenues, VenueCache, Venues};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

pub fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The run log, as the database keeps it: `last` is the latest *finished* run, by start then ID.
#[derive(Debug, Clone, Default)]
pub struct MemoryRuns {
    pub runs: BTreeMap<i64, RunRecord>,
}

impl MemoryRuns {
    fn latest(&self, wanted: impl Fn(&RunRecord) -> bool) -> Option<RunRecord> {
        self.runs
            .values()
            .filter(|run| wanted(run))
            .max_by_key(|run| (run.started_at, run.id))
            .cloned()
    }
}

impl RunLog for MemoryRuns {
    fn start(&mut self, now: Timestamp) -> Result<i64, StoreError> {
        let id = self.runs.keys().next_back().map_or(1, |last| last + 1);
        let run = RunRecord {
            id,
            started_at: now,
            finished_at: None,
            outcome: None,
        };
        self.runs.insert(id, run);
        Ok(id)
    }

    fn finish(
        &mut self,
        run_id: i64,
        outcome: &RunOutcome,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let run = self
            .runs
            .get_mut(&run_id)
            .ok_or_else(|| StoreError::Missing(format!("run {run_id}")))?;
        run.finished_at = Some(now);
        run.outcome = Some(outcome.clone());
        Ok(())
    }

    fn last(&mut self) -> Result<Option<RunRecord>, StoreError> {
        Ok(self.latest(|run| run.finished_at.is_some()))
    }

    fn last_successful(&mut self) -> Result<Option<RunRecord>, StoreError> {
        Ok(self.latest(|run| run.outcome.as_ref().is_some_and(|o| o.ok)))
    }
}

/// Everything the app keeps.
#[derive(Debug, Clone, Default)]
pub struct CheckState {
    pub events: MemoryEventStore,
    pub prizes: MemoryPrizeStore,
    pub players: MemoryPlayers,
    pub notifications: MemoryNotificationLog,
    pub store_events: MemoryStoreEvents,
    pub venues: MemoryVenues,
    pub products: MemoryProductStore,
    pub prices: MemoryTicketPriceStore,
    pub runs: MemoryRuns,
}

/// One work at a time, and never two on one thread.
#[derive(Debug, Default)]
struct Gate {
    holder: Mutex<Option<ThreadId>>,
    free: Condvar,
}

impl Gate {
    fn enter(self: &Arc<Self>) -> Pass {
        let me = thread::current().id();
        let mut holder = locked(&self.holder);
        assert!(
            *holder != Some(me),
            "a transaction began on a thread that already holds one"
        );
        while holder.is_some() {
            holder = self
                .free
                .wait(holder)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *holder = Some(me);
        Pass(Arc::clone(self))
    }
}

/// Holds the gate until dropped.
#[derive(Debug)]
struct Pass(Arc<Gate>);

impl Drop for Pass {
    fn drop(&mut self) {
        *locked(&self.0.holder) = None;
        self.0.free.notify_one();
    }
}

/// Transactions over a [`CheckState`]; clones share it.
#[derive(Debug, Clone, Default)]
pub struct CheckUow {
    shared: Arc<Mutex<CheckState>>,
    gate: Arc<Gate>,
    failing: Arc<Mutex<Option<StoreError>>>,
}

impl CheckUow {
    /// What is committed now.
    pub fn state(&self) -> CheckState {
        locked(&self.shared).clone()
    }

    /// Changes the committed state directly (seeding a test).
    pub fn update<R>(&self, change: impl FnOnce(&mut CheckState) -> R) -> R {
        change(&mut locked(&self.shared))
    }

    /// Every transaction begun from now on fails with `error` (`None`: they work again).
    pub fn fail_with(&self, error: Option<StoreError>) {
        *locked(&self.failing) = error;
    }
}

impl UnitOfWorkFactory for CheckUow {
    type Work = CheckWork;

    fn begin(&self) -> Result<CheckWork, StoreError> {
        if let Some(error) = locked(&self.failing).clone() {
            return Err(error);
        }
        let pass = self.gate.enter();
        Ok(CheckWork {
            state: self.state(),
            shared: Arc::clone(&self.shared),
            _pass: pass,
        })
    }
}

/// One transaction of a [`CheckUow`].
#[derive(Debug)]
pub struct CheckWork {
    pub state: CheckState,
    shared: Arc<Mutex<CheckState>>,
    _pass: Pass,
}

impl UnitOfWork for CheckWork {
    fn commit(self) -> Result<(), StoreError> {
        *locked(&self.shared) = self.state;
        Ok(())
    }
}

impl Events for CheckWork {
    fn events(&mut self) -> &mut dyn EventStore {
        &mut self.state.events
    }
}

impl Prizes for CheckWork {
    fn prizes(&mut self) -> &mut dyn PrizeStore {
        &mut self.state.prizes
    }
}

impl Players for CheckWork {
    fn players(&mut self) -> &mut dyn PlayerStore {
        &mut self.state.players
    }
}

impl Attendance for CheckWork {
    fn attendance(&mut self) -> &mut dyn AttendanceStore {
        &mut self.state.players
    }
}

impl Notifications for CheckWork {
    fn notifications(&mut self) -> &mut dyn NotificationLog {
        &mut self.state.notifications
    }
}

impl StoreEvents for CheckWork {
    fn store_events(&mut self) -> &mut dyn StoreEventStore {
        &mut self.state.store_events
    }
}

impl Venues for CheckWork {
    fn venues(&mut self) -> &mut dyn VenueCache {
        &mut self.state.venues
    }
}

impl TournamentVenues for CheckWork {
    fn tournament_venues(&mut self) -> Result<Vec<String>, StoreError> {
        let tracked = self.state.events.regionals()?;
        Ok(tracked.into_iter().map(|t| t.regional.venue).collect())
    }
}

impl Products for CheckWork {
    fn products(&mut self) -> &mut dyn ProductStore {
        &mut self.state.products
    }
}

impl Prices for CheckWork {
    fn prices(&mut self) -> &mut dyn TicketPriceStore {
        &mut self.state.prices
    }
}

impl Runs for CheckWork {
    fn runs(&mut self) -> &mut dyn RunLog {
        &mut self.state.runs
    }
}

impl Stats for CheckWork {
    fn stats(&mut self) -> &mut dyn StatsStore {
        self
    }
}

/// The counts of what is stored, as the database counts its rows.
impl StatsStore for CheckWork {
    fn counts(&mut self) -> Result<DataCounts, StoreError> {
        let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
        let unread = self.state.notifications.unread_count()?;
        Ok(DataCounts {
            tournaments: count(self.state.events.regionals()?.len()),
            store_events: count(self.state.store_events.stored()?.len()),
            products: count(self.state.products.stored()?.len()),
            players: count(PlayerStore::all(&mut self.state.players)?.len()),
            unread_alerts: unread,
        })
    }
}
