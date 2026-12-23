/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:39.705090
+ Revised: 	2026/12/23 15:00:29.835355
*/

//! The panels a tournament can have open on the Tournaments tab's card and in the Map tab's side panel: its prize table
//! and the strip of saved players. Which are open is kept here and saved by the tab that holds it, when told
//! ([`PanelsChange`]).
//!
//! Marking someone as going is a database write, so it runs on a worker: the chip shows the choice at once, and nothing
//! else is sent for that player until the write is done. A tab that tells the panels when it shows the tournaments read
//! again ([`TournamentPanels::kept_until_read_again`]) has the choice count until then, so the card never shows the old
//! choice in between; a failed write stops counting at once.

use super::{
    PlayerStrip, PrizeKey, PrizeTablePanel,
    players::{going_button, going_line},
    prizes::{ImageOf, PrizeImages, prizes_button},
};
use crate::{
    Located,
    background::{self, Failures, Job, JobError},
    controls::Button,
    messages,
};
use bounty_board_check::RegionalView;
use bounty_board_core::{
    enlarged::EnlargedPicture, failures::unexpected_failure_text, store::UnitOfWorkFactory,
};
use bounty_board_players::{Attendance, Going, Player, PlayerError, Players, SavedPlayers};
use bounty_board_settings::Browsers;
use gpui::{AnyElement, App, Context, Entity, EventEmitter, IntoElement};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const GOING_THREAD: &str = "bounty-board-going";

/// Who goes where, as the panels change it; called from background jobs.
pub trait GoingData: Send + Sync {
    fn set_going(&self, regional_id: i64, player_id: i64, going: Going) -> Result<(), PlayerError>;
}

impl<F> GoingData for SavedPlayers<F>
where
    F: UnitOfWorkFactory + Send + Sync,
    F::Work: Players + Attendance,
{
    fn set_going(&self, regional_id: i64, player_id: i64, going: Going) -> Result<(), PlayerError> {
        Self::set_going(self, regional_id, player_id, going)
    }
}

#[derive(Clone)]
pub struct PanelServices {
    pub going: Arc<dyn GoingData>,
    /// What to show for a prize picture's address: `PrizePictures::image`. It looks on disk: the tab calls it on the
    /// worker that reads the tournaments ([`super::prize_images`]) and gives the panels what it found
    /// ([`TournamentPanels::show_images`]).
    pub image: ImageOf,
    pub browsers: Arc<Browsers>,
}

/// What the tab that holds the panels is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelsChange {
    /// Which panels are open changed: save it with the tab's filters.
    Opened,
    /// Who is going changed: read the tournaments again.
    Reread,
}

/// A going choice the tab's tournaments don't show yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    /// Being written.
    Writing(Going),
    /// Written (or failed to be, and the user was told): waiting for the tournaments read again after it.
    Written(Going),
}

impl Pending {
    fn going(self) -> Going {
        match self {
            Self::Writing(going) | Self::Written(going) => going,
        }
    }
}

/// When a written going choice stops counting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Settle {
    /// Once the write is done.
    OnWrite,
    /// Once the tab shows the tournaments read again after it.
    OnReadAgain,
}

/// The panels of one tab's tournaments.
pub struct TournamentPanels {
    services: PanelServices,
    prizes: BTreeSet<i64>,
    players: BTreeSet<i64>,
    /// The going choices not shown yet, by (tournament, player): shown as made until the tournaments read again after
    /// their write are.
    saving: BTreeMap<(i64, i64), Pending>,
    settle: Settle,
    enlarged: EnlargedPicture<PrizeKey>,
    /// As at the last read: what the prize pictures are drawn from.
    images: Arc<PrizeImages>,
}

impl EventEmitter<PanelsChange> for TournamentPanels {}

impl TournamentPanels {
    /// The tournaments whose prize table, and those whose players' strip, were left open.
    pub fn new(
        services: PanelServices,
        prizes: impl IntoIterator<Item = i64>,
        players: impl IntoIterator<Item = i64>,
    ) -> Self {
        Self {
            services,
            prizes: prizes.into_iter().collect(),
            players: players.into_iter().collect(),
            saving: BTreeMap::new(),
            settle: Settle::OnWrite,
            enlarged: EnlargedPicture::default(),
            images: Arc::default(),
        }
    }

    /// A written choice keeps counting until the tab shows the tournaments read again after it: the tab calls
    /// [`Self::read_again`] each time it shows a read.
    #[must_use]
    pub fn kept_until_read_again(mut self) -> Self {
        self.settle = Settle::OnReadAgain;
        self
    }

    /// The tournaments whose prize table is open, to be remembered.
    pub fn open_prizes(&self) -> &BTreeSet<i64> {
        &self.prizes
    }

    /// The tournaments whose players' strip is open, to be remembered.
    pub fn open_players(&self) -> &BTreeSet<i64> {
        &self.players
    }

    pub fn prizes_open(&self, regional_id: i64) -> bool {
        self.prizes.contains(&regional_id)
    }

    pub fn players_open(&self, regional_id: i64) -> bool {
        self.players.contains(&regional_id)
    }

    /// Who is going to the tournament: `saved`, with the choices still being written counted as made.
    pub fn going(&self, regional_id: i64, saved: &BTreeSet<i64>) -> BTreeSet<i64> {
        let mut going = saved.clone();
        let here = self.saving.iter().filter(|((id, _), _)| *id == regional_id);
        for ((_, player), choice) in here {
            match choice.going() {
                Going::Yes => going.insert(*player),
                Going::No => going.remove(player),
            };
        }
        going
    }

    pub fn toggle_prizes(&mut self, regional_id: i64, cx: &mut Context<Self>) {
        if !self.prizes.remove(&regional_id) {
            self.prizes.insert(regional_id);
        }
        Self::opened(cx);
    }

    /// Open the players' strip, as Register does too.
    pub fn show_players(&mut self, regional_id: i64, cx: &mut Context<Self>) {
        self.players.insert(regional_id);
        Self::opened(cx);
    }

    pub fn hide_players(&mut self, regional_id: i64, cx: &mut Context<Self>) {
        self.players.remove(&regional_id);
        Self::opened(cx);
    }

    fn opened(cx: &mut Context<Self>) {
        cx.emit(PanelsChange::Opened);
        cx.notify();
    }

    /// Mark the player as going (or not) to the tournament, as `(tournament, player)`; a choice already being written
    /// is left to finish.
    pub fn set_going(&mut self, key: (i64, i64), going: Going, cx: &mut Context<Self>) {
        if matches!(self.saving.get(&key), Some(Pending::Writing(_))) {
            return;
        }
        self.saving.insert(key, Pending::Writing(going));
        cx.notify();
        let data = Arc::clone(&self.services.going);
        // writing the app's own data has no failure of its own to foresee
        let job = Job::new(GOING_THREAD)
            .failures(Failures::Bugs)
            .awaited_at_quit();
        background::run(
            job,
            cx,
            move || data.set_going(key.0, key.1, going),
            move |this, saved, cx| this.saved(key, saved, cx),
        );
    }

    /// The choice is in the database (or it is not, and the user is told), so it is read again. Kept until the tab
    /// shows what it reads, the choice still counts and nothing is drawn anew in between, as the old choice would show.
    fn saved(
        &mut self,
        key: (i64, i64),
        saved: Result<(), JobError<PlayerError>>,
        cx: &mut Context<Self>,
    ) {
        match (&saved, self.saving.get_mut(&key)) {
            (Ok(()), Some(pending)) if self.settle == Settle::OnReadAgain => {
                *pending = Pending::Written(pending.going());
            }
            _ => {
                self.saving.remove(&key);
                cx.notify();
            }
        }
        if let Err(error) = saved {
            messages::error(error.text(|error| unexpected_failure_text(error)), cx);
        }
        cx.emit(PanelsChange::Reread);
    }

    /// The tab shows the tournaments read again, and `images`, what their prize pictures were found to be drawn from
    /// then: the tables draw them from it, with nothing looked up while drawing.
    pub fn show_images(&mut self, images: PrizeImages) {
        self.images = Arc::new(images);
    }

    /// The tab shows the tournaments read again: the choices whose write was done before are in them, so they count no
    /// more. Only [`Self::kept_until_read_again`] panels keep them that long.
    pub fn read_again(&mut self) {
        self.saving
            .retain(|_, pending| matches!(pending, Pending::Writing(_)));
    }
}

/// The parts of the tournament `view` that `panels` opens, for its card.
pub struct Panels<'a> {
    panels: &'a Entity<TournamentPanels>,
    view: &'a RegionalView,
}

impl TournamentPanels {
    /// The parts of `view`'s card that these panels draw.
    pub fn of<'a>(panels: &'a Entity<Self>, view: &'a RegionalView) -> Panels<'a> {
        Panels { panels, view }
    }
}

impl Panels<'_> {
    fn name(&self, part: &str) -> String {
        format!("tournament-{}-{part}", self.view.id)
    }

    /// "Prizes", called `tournament-<id>-prizes`.
    pub fn prizes_button(&self, cx: &App) -> Button {
        let (id, panels) = (self.view.id, self.panels.clone());
        prizes_button(self.name("prizes"), self.panels.read(cx).prizes_open(id))
            .on_click(move |_, _, cx| panels.update(cx, |panels, cx| panels.toggle_prizes(id, cx)))
    }

    /// "Who's going", called `tournament-<id>-going`.
    pub fn going_button(&self, cx: &App) -> Button {
        let (id, panels) = (self.view.id, self.panels.clone());
        let open = self.panels.read(cx).players_open(id);
        going_button(self.name("going"), open).on_click(move |_, _, cx| {
            panels.update(cx, |panels, cx| {
                if open {
                    panels.hide_players(id, cx);
                } else {
                    panels.show_players(id, cx);
                }
            });
        })
    }

    /// Who is going, when somebody is.
    pub fn going_line(&self, players: &[Player], cx: &App) -> Option<AnyElement> {
        let going = self.panels.read(cx).going(self.view.id, &self.view.going);
        going_line(&self.name("going-line"), players, &going, cx)
    }

    /// The prize table, while it is open.
    pub fn prize_table(&self, cx: &App) -> Option<AnyElement> {
        let panels = self.panels.read(cx);
        let id = self.view.id;
        if !panels.prizes_open(id) {
            return None;
        }
        let keeper = self.panels.clone();
        let act = move |act: super::PrizeAct, _: &mut gpui::Window, cx: &mut App| {
            keeper.update(cx, |panels, cx| {
                act.apply(&mut panels.enlarged);
                cx.notify();
            });
        };
        let services = &panels.services;
        let table = PrizeTablePanel::new(
            id,
            (&self.view.prizes, &self.view.prize_pictures),
            (&panels.images, &services.browsers),
            (&panels.enlarged, act),
        );
        Some(table.located(self.name("prize-table")).into_any_element())
    }

    /// The strip of saved players, while it is open.
    pub fn player_strip(&self, players: &[Player], cx: &App) -> Option<AnyElement> {
        let panels = self.panels.read(cx);
        let id = self.view.id;
        if !panels.players_open(id) {
            return None;
        }
        let going = panels.going(id, &self.view.going);
        let strip = PlayerStrip::new(id, (players, going), self.panels.clone());
        Some(strip.located(self.name("player-strip")).into_any_element())
    }
}
