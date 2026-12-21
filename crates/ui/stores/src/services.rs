/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:30.967062
+ Revised: 	2026/12/21 02:15:30.967062
*/

//! What the tab needs of the model.

use bounty_board_alerts::Notifications;
use bounty_board_check::{
    Board, Scheduler, StoreEventView, StoreWatch,
    board::{BoardWork, DatedChange},
    scheduler::SchedulerWork,
};
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use bounty_board_entries::{EntryError, EntryPlayers};
use bounty_board_settings::SettingsLocked;
use bounty_board_ui_shared::store_event::{self, EntryData};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// What the tab reads and asks for. Called from background jobs, except the last four, which answer from memory or
/// change a setting.
pub trait StoresData: Send + Sync {
    /// The store events within `radius_km` of home, by start time.
    fn store_events(&self, radius_km: i64) -> Result<Vec<StoreEventView>, StoreError>;

    /// An event's changes, the newest first.
    fn changes(&self, event_id: i64) -> Result<Vec<DatedChange>, StoreError>;

    /// Makes the store a favourite, or no longer one; whether it is one now.
    fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked>;

    /// Whether the last search this run reached `radius_km` around home.
    fn covers(&self, radius_km: i64) -> bool;

    /// Asks for TCG+ to be searched now, on its own; [`Self::searching`] from then on.
    fn search_again(&self);

    /// Whether TCG+ is being searched, on its own or in a full check.
    fn searching(&self) -> bool;
}

/// The same, on the model.
pub struct FromModel<F> {
    pub board: Arc<Board<F>>,
    pub stores: Arc<StoreWatch<F>>,
    pub scheduler: Arc<Scheduler<F>>,
}

impl<F> StoresData for FromModel<F>
where
    F: UnitOfWorkFactory + 'static,
    F::Work: BoardWork + SchedulerWork + Notifications,
{
    fn store_events(&self, radius_km: i64) -> Result<Vec<StoreEventView>, StoreError> {
        self.board.store_events(Some(radius_km))
    }

    fn changes(&self, event_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        self.board.store_event_changes(event_id)
    }

    fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked> {
        self.stores.toggle_favourite(store_id)
    }

    fn covers(&self, radius_km: i64) -> bool {
        self.stores.covers(radius_km)
    }

    fn search_again(&self) {
        self.scheduler.trigger_stores_check();
    }

    fn searching(&self) -> bool {
        self.scheduler.checking() || self.scheduler.checking_stores()
    }
}

#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn StoresData>,
    /// What the store events' cards need: one set for the whole window, shared with the Map tab.
    pub cards: store_event::Services,
}

/// What one read asks for: the radius listed and the events whose history is open.
pub(crate) type Asked = (i64, BTreeSet<i64>);

/// What the tab shows, as one read found it.
pub(crate) struct Snapshot {
    pub(crate) views: Vec<StoreEventView>,
    /// The changes of each event listed whose history was open when it was asked for.
    pub(crate) history: BTreeMap<i64, Vec<DatedChange>>,
    /// Who is signed in to TCG+.
    pub(crate) players: EntryPlayers,
}

impl Snapshot {
    pub(crate) fn read(
        data: &dyn StoresData,
        entries: &dyn EntryData,
        (radius_km, open): Asked,
    ) -> Result<Self, EntryError> {
        let views = data.store_events(radius_km)?;
        let listed = views.iter().map(|view| view.event.id);
        let mut history = BTreeMap::new();
        for id in listed.filter(|id| open.contains(id)) {
            history.insert(id, data.changes(id)?);
        }
        Ok(Self {
            views,
            history,
            players: entries.signed_in_players()?,
        })
    }
}
