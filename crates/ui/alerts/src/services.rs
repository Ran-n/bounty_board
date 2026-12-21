/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:38.792067
+ Revised: 	2026/12/21 01:46:38.792067
*/

//! What the tab needs of the model.

use bounty_board_alerts::{
    DispatchResult, NotificationRecord, NotificationSetup, Notifications,
    delivery_words::{PlayerNames, player_names},
};
use bounty_board_check::{Board, board::BoardWork};
use bounty_board_core::{
    clock::Clock,
    store::{StoreError, UnitOfWorkFactory},
};
use bounty_board_players::{Attendance, PlayerError, Players, SavedPlayers};
use bounty_board_settings::{Browsers, SettingsRepository};
use std::sync::Arc;

/// What the tab reads and asks for. Called from background jobs only.
pub trait AlertsData: Send + Sync {
    /// The latest alerts, the newest first.
    fn notifications(&self) -> Result<Vec<NotificationRecord>, StoreError>;

    /// Who each saved player is, for the deliveries that name them by ID.
    fn player_names(&self) -> Result<PlayerNames, PlayerError>;

    /// Marks every alert read; how many were unread.
    fn mark_all_read(&self) -> Result<i64, StoreError>;

    /// Logs a test alert and sends it on every channel that is on.
    fn send_test(&self) -> Result<DispatchResult, StoreError>;
}

/// The same, on the model.
pub struct FromModel<F> {
    pub board: Arc<Board<F>>,
    pub players: Arc<SavedPlayers<F>>,
    pub setup: Arc<NotificationSetup<F>>,
}

impl<F> AlertsData for FromModel<F>
where
    F: UnitOfWorkFactory + Send + Sync,
    F::Work: BoardWork + Players + Attendance + Notifications,
{
    fn notifications(&self) -> Result<Vec<NotificationRecord>, StoreError> {
        self.board.notifications()
    }

    fn player_names(&self) -> Result<PlayerNames, PlayerError> {
        Ok(player_names(&self.players.all()?))
    }

    fn mark_all_read(&self) -> Result<i64, StoreError> {
        self.board.mark_all_read()
    }

    fn send_test(&self) -> Result<DispatchResult, StoreError> {
        self.setup.send_test()
    }
}

#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn AlertsData>,
    pub settings: Arc<dyn SettingsRepository>,
    pub browsers: Arc<Browsers>,
    pub clock: Arc<dyn Clock>,
}

/// The log as one read found it, with who each player ID in a delivery is.
pub(crate) struct Log {
    pub(crate) records: Vec<NotificationRecord>,
    pub(crate) names: PlayerNames,
}

impl Log {
    pub(crate) fn read(data: &dyn AlertsData) -> Result<Self, PlayerError> {
        Ok(Self {
            records: data.notifications()?,
            names: data.player_names()?,
        })
    }
}
