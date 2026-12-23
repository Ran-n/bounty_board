/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.325609
+ Revised: 	2026/12/21 06:14:57.016712
*/

//! What the tab needs of the model.

use bounty_board_check::{
    Board, RegionalView, Scheduler, StoreEventView, StoreWatch, board::BoardWork,
    scheduler::SchedulerWork,
};
use bounty_board_core::{
    clock::Clock,
    geo::Coordinates,
    store::{StoreError, UnitOfWorkFactory},
};
use bounty_board_entries::{EntryError, EntryPlayers};
use bounty_board_map::TileSource;
use bounty_board_players::{Player, PlayerError, Players, SavedPlayers};
use bounty_board_settings::{Browsers, SettingsLocked, SettingsRepository};
use bounty_board_stores::{GeocodeVenues, StoreEvents, TournamentVenues, Venues};
use bounty_board_ui_shared::{
    store_event,
    tournament::{PanelServices, PrizeImages, prize_images},
};
use std::sync::Arc;

/// What the tab reads and asks for. The reads are called from background jobs; the rest wait for nothing.
pub trait MapData: Send + Sync {
    /// Every tournament, as the window shows it.
    fn regionals(&self) -> Result<Vec<RegionalView>, StoreError>;

    /// The store events near home.
    fn store_events(&self) -> Result<Vec<StoreEventView>, StoreError>;

    /// The saved players, for the panels' strips and who is going.
    fn players(&self) -> Result<Vec<Player>, PlayerError>;

    /// The regions of `views`, known ones first.
    fn regions(&self, views: &[RegionalView]) -> Vec<String>;

    /// The tournament types of `views`, known ones first.
    fn tournament_types(&self, views: &[RegionalView]) -> Vec<String>;

    /// Saves a point picked on the map as home.
    fn set_home_at(&self, place: Coordinates) -> Result<(), SettingsLocked>;

    /// Searches the store events around home now, without the rest of a check.
    fn search_stores(&self);

    /// Marks or unmarks a favourite store; whether it is one now.
    fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked>;
}

/// The same, on the model.
pub struct FromModel<F> {
    pub board: Arc<Board<F>>,
    pub players: Arc<SavedPlayers<F>>,
    pub places: Arc<GeocodeVenues<F>>,
    pub scheduler: Arc<Scheduler<F>>,
    pub stores: Arc<StoreWatch<F>>,
}

impl<F> MapData for FromModel<F>
where
    F: UnitOfWorkFactory + Send + Sync + 'static,
    F::Work: BoardWork + SchedulerWork + Players + StoreEvents + Venues + TournamentVenues,
{
    fn regionals(&self) -> Result<Vec<RegionalView>, StoreError> {
        self.board.regionals()
    }

    fn store_events(&self) -> Result<Vec<StoreEventView>, StoreError> {
        self.board.store_events(None)
    }

    fn players(&self) -> Result<Vec<Player>, PlayerError> {
        self.players.all()
    }

    fn regions(&self, views: &[RegionalView]) -> Vec<String> {
        self.board.regions(views)
    }

    fn tournament_types(&self, views: &[RegionalView]) -> Vec<String> {
        self.board.tournament_types(views)
    }

    fn set_home_at(&self, place: Coordinates) -> Result<(), SettingsLocked> {
        self.places.set_home_at(place)
    }

    fn search_stores(&self) {
        self.scheduler.trigger_stores_check();
    }

    fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked> {
        self.stores.toggle_favourite(store_id)
    }
}

#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn MapData>,
    pub settings: Arc<dyn SettingsRepository>,
    pub browsers: Arc<Browsers>,
    pub clock: Arc<dyn Clock>,
    /// Where the basemap's tiles come from.
    pub tiles: Arc<dyn TileSource>,
    /// The tournament panels' (prizes, who's going).
    pub panels: PanelServices,
    /// The store panel's (entries, details), one for the whole window.
    pub store_events: store_event::Services,
}

/// Why a read of the tab came to nothing.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ReadError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Players(#[from] PlayerError),
    #[error(transparent)]
    Entries(#[from] EntryError),
}

/// Whether a read takes the store events too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoresWanted {
    Yes,
    No,
}

/// What one read found.
pub(crate) struct Snapshot {
    pub(crate) views: Vec<RegionalView>,
    /// `None` when they weren't asked for.
    pub(crate) store_views: Option<Vec<StoreEventView>>,
    pub(crate) players: Vec<Player>,
    /// Who is signed in to TCG+, for the store panel's entries.
    pub(crate) entry: EntryPlayers,
    pub(crate) types: Vec<String>,
    pub(crate) regions: Vec<String>,
    /// What the tournaments' prize pictures are drawn from, looked up here rather than while drawing.
    pub(crate) images: PrizeImages,
}

impl Snapshot {
    /// Reads the tournaments, the store events when `stores_wanted`, the players and who is signed in.
    pub(crate) fn read(services: &Services, stores: StoresWanted) -> Result<Self, ReadError> {
        let data = &services.data;
        let views = data.regionals()?;
        let wanted = stores == StoresWanted::Yes;
        let store_views = wanted.then(|| data.store_events()).transpose()?;
        Ok(Self {
            types: data.tournament_types(&views),
            regions: data.regions(&views),
            store_views,
            players: data.players()?,
            entry: services.store_events.entries.signed_in_players()?,
            images: prize_images(&services.panels.image, &views),
            views,
        })
    }
}
