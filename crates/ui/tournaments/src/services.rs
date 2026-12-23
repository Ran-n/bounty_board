/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:09.878170
+ Revised: 	2026/12/21 06:14:56.951593
*/

//! What the tab needs of the model.

use bounty_board_check::{Board, RegionalView, board::BoardWork, board::DatedChange};
use bounty_board_core::{
    clock::Clock,
    store::{StoreError, UnitOfWorkFactory},
};
use bounty_board_events::calendar::CalendarError;
use bounty_board_players::{Attendance, Player, PlayerError, Players, SavedPlayers};
use bounty_board_settings::SettingsRepository;
use bounty_board_ui_shared::tournament::{ImageOf, PanelServices, PrizeImages, prize_images};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// What the tab reads. Called from background jobs only.
pub trait TournamentsData: Send + Sync {
    /// Every tournament, as the window shows it.
    fn regionals(&self) -> Result<Vec<RegionalView>, StoreError>;

    /// A tournament's changes and its page's, the newest first.
    fn changes(&self, regional_id: i64) -> Result<Vec<DatedChange>, StoreError>;

    /// The saved players, in their order.
    fn players(&self) -> Result<Vec<Player>, PlayerError>;

    /// The regions of `views`, known ones in their order first.
    fn regions(&self, views: &[RegionalView]) -> Vec<String>;

    /// The tournament types of `views`, known ones in their order first.
    fn tournament_types(&self, views: &[RegionalView]) -> Vec<String>;

    /// The dated ones of `views` as a calendar file.
    fn calendar(&self, views: &[RegionalView]) -> Result<String, CalendarError>;
}

/// The same, on the model.
pub struct FromModel<F> {
    pub board: Arc<Board<F>>,
    pub players: Arc<SavedPlayers<F>>,
}

impl<F> TournamentsData for FromModel<F>
where
    F: UnitOfWorkFactory + Send + Sync,
    F::Work: BoardWork + Players + Attendance,
{
    fn regionals(&self) -> Result<Vec<RegionalView>, StoreError> {
        self.board.regionals()
    }

    fn changes(&self, regional_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        self.board.changes(regional_id)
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

    fn calendar(&self, views: &[RegionalView]) -> Result<String, CalendarError> {
        self.board.calendar(views)
    }
}

#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn TournamentsData>,
    /// Who is going, the prize pictures and the browser, for the panels a card opens.
    pub panels: PanelServices,
    pub settings: Arc<dyn SettingsRepository>,
    pub clock: Arc<dyn Clock>,
}

/// What the tab shows, as one read found it: the tournaments, the saved players, and the history of each card that
/// was open when the read started.
pub(crate) struct Snapshot {
    pub(crate) views: Vec<RegionalView>,
    pub(crate) players: Vec<Player>,
    pub(crate) history: BTreeMap<i64, Vec<DatedChange>>,
    pub(crate) regions: Vec<String>,
    pub(crate) types: Vec<String>,
    /// What the tournaments' prize pictures are drawn from, looked up here rather than while drawing.
    pub(crate) images: PrizeImages,
}

impl Snapshot {
    /// Reads everything, `expanded` being the tournaments whose history is open, and finds what `image` says their
    /// prize pictures are drawn from.
    pub(crate) fn read(
        (data, image): (&dyn TournamentsData, &ImageOf),
        expanded: &BTreeSet<i64>,
    ) -> Result<Self, PlayerError> {
        let views = data.regionals()?;
        let open = views.iter().filter(|view| expanded.contains(&view.id));
        let history = open.map(|view| Ok((view.id, data.changes(view.id)?)));
        let history = history.collect::<Result<_, StoreError>>()?;
        Ok(Self {
            players: data.players()?,
            regions: data.regions(&views),
            types: data.tournament_types(&views),
            images: prize_images(image, &views),
            history,
            views,
        })
    }
}
