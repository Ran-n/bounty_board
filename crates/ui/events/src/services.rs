/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:48:08.532204
+ Revised: 	2026/12/20 14:48:08.532204
*/

//! What the tab needs of the model.

use bounty_board_check::{Board, board::BoardWork};
use bounty_board_core::{
    clock::Clock,
    store::{StoreError, UnitOfWorkFactory},
    tracking::TrackedPage,
};
use bounty_board_settings::{Browsers, SettingsRepository};
use std::sync::Arc;

/// What the tab reads. Called from background jobs only.
pub trait EventsData: Send + Sync {
    /// Every event page, in the site's order.
    fn pages(&self) -> Result<Vec<TrackedPage>, StoreError>;
}

/// The same, on the model.
pub struct FromModel<F> {
    pub board: Arc<Board<F>>,
}

impl<F> EventsData for FromModel<F>
where
    F: UnitOfWorkFactory,
    F::Work: BoardWork,
{
    fn pages(&self) -> Result<Vec<TrackedPage>, StoreError> {
        self.board.pages()
    }
}

#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn EventsData>,
    pub settings: Arc<dyn SettingsRepository>,
    pub browsers: Arc<Browsers>,
    pub clock: Arc<dyn Clock>,
}
