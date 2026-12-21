/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:24.682652
+ Revised: 	2026/12/20 15:29:24.682652
*/

//! What a store event's card needs of the model.

use crate::background::Gate;
use bounty_board_core::{clock::Clock, store::UnitOfWorkFactory};
use bounty_board_entries::{
    Answer, Area, Arming, AutoEntries, AutoEntryRules, Entering, EntryError, EntryPlayers,
    EntryResult, EntryRules, Lookups, Slot, StoreEntries,
};
use bounty_board_players::Players;
use bounty_board_settings::{Browsers, SettingsRepository};
use bounty_board_stores::{StoreEvent, StoreEventPages, StoreEvents};
use std::sync::Arc;

/// TCG+ pages read at once; the rest wait their turn (many details left open are read again on start).
pub const MAX_READING: usize = 4;

/// The players' entries: called from background jobs, except the two [`Lookups`], which answer from memory.
pub trait EntryData: Lookups + Send + Sync {
    fn signed_in_players(&self) -> Result<EntryPlayers, EntryError>;
    fn enter(&self, player_id: i64, event_id: i64) -> Result<Entering, EntryError>;
    fn register(
        &self,
        player_id: i64,
        event_id: i64,
        answers: &[Answer],
    ) -> Result<EntryResult, EntryError>;
    fn cancel(&self, player_id: i64, event_id: i64) -> Result<EntryResult, EntryError>;
    /// Shows the event's page in the TCG+ window, centred `over` the app's, until it closes.
    fn cancel_on_site(
        &self,
        player_id: i64,
        event: &StoreEvent,
        over: Option<Area>,
    ) -> Result<EntryResult, EntryError>;
    fn arm(&self, player_id: i64, event_id: i64) -> Result<Option<Entering>, EntryError>;
    fn disarm(&self, player_id: i64, event_id: i64) -> Result<(), EntryError>;
    fn add_habit(&self, player_id: i64, event: &StoreEvent) -> Result<(), EntryError>;
}

/// [`EntryData`] on the model's use cases.
pub struct FromModel<F> {
    pub entries: Arc<StoreEntries<F>>,
    pub auto_entries: Arc<AutoEntries<F>>,
    pub rules: Arc<AutoEntryRules<F>>,
}

impl<F> Lookups for FromModel<F>
where
    F: UnitOfWorkFactory + Clone,
    F::Work: Players + StoreEvents + Arming + EntryRules,
{
    fn is_entered(&self, slot: Slot) -> Option<bool> {
        self.entries.entered(slot.player_id, slot.event_id)
    }

    fn is_armed(&self, slot: Slot) -> bool {
        let armed = self.auto_entries.armed(slot.event_id);
        armed.contains(&slot.player_id)
    }
}

impl<F> EntryData for FromModel<F>
where
    F: UnitOfWorkFactory + Clone + Send + Sync,
    F::Work: Players + StoreEvents + Arming + EntryRules,
{
    fn signed_in_players(&self) -> Result<EntryPlayers, EntryError> {
        self.entries.signed_in_players()
    }

    fn enter(&self, player_id: i64, event_id: i64) -> Result<Entering, EntryError> {
        self.entries.enter(player_id, event_id)
    }

    fn register(
        &self,
        player_id: i64,
        event_id: i64,
        answers: &[Answer],
    ) -> Result<EntryResult, EntryError> {
        self.entries.register(player_id, event_id, answers)
    }

    fn cancel(&self, player_id: i64, event_id: i64) -> Result<EntryResult, EntryError> {
        self.entries.cancel(player_id, event_id)
    }

    fn cancel_on_site(
        &self,
        player_id: i64,
        event: &StoreEvent,
        over: Option<Area>,
    ) -> Result<EntryResult, EntryError> {
        self.entries
            .cancel_on_site(player_id, event.id, &event.link(), over)
    }

    fn arm(&self, player_id: i64, event_id: i64) -> Result<Option<Entering>, EntryError> {
        self.auto_entries.arm(player_id, event_id)
    }

    fn disarm(&self, player_id: i64, event_id: i64) -> Result<(), EntryError> {
        self.auto_entries.disarm(player_id, event_id)
    }

    fn add_habit(&self, player_id: i64, event: &StoreEvent) -> Result<(), EntryError> {
        self.rules.add_habit(player_id, event).map(drop)
    }
}

/// One for the whole window, cloned for each tab that draws store events.
#[derive(Clone)]
pub struct Services {
    pub entries: Arc<dyn EntryData>,
    pub pages: Arc<StoreEventPages>,
    pub settings: Arc<dyn SettingsRepository>,
    pub browsers: Arc<Browsers>,
    pub clock: Arc<dyn Clock>,
    /// `Gate::new(MAX_READING)`: every clone takes its turn at the same one.
    pub reading: Gate,
}
