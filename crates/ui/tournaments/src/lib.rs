/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:09.640584
+ Revised: 	2026/12/21 06:14:56.915783
*/

//! The Tournaments tab: Regionals, Treasure Cups and Extra Grand Battles by month. Above the cards, the search, the
//! distance from home, who is going, the tournament types, the regions, and past and removed ones; all remembered
//! between runs, as are the panels each card leaves open. What is listed, in which lines, and what each card says is
//! `bounty_board_check::regional_list`'s, `month_rows`' and `regional_card`'s, and the chips' and distances' rules
//! `bounty_board_events::tournament_list`'s; here they are read ([`services`]), drawn (`draw`, `card`) and kept.

mod badges;
mod card;
mod draw;
mod export;
#[cfg(feature = "test-driver")]
mod inspect;
mod rows;
pub mod services;
#[cfg(test)]
mod tests;

pub use services::{FromModel, Services, TournamentsData};

use bounty_board_check::{
    MonthRow, OpenCards, RegionalList, RegionalView, board::DatedChange, month_rows,
};
use bounty_board_core::clock::local_date;
use bounty_board_players::Player;
use bounty_board_settings::{Settings, ViewState, home_of, view_state::RegionalFilters};
use bounty_board_ui_shared::{
    Loader,
    controls::CardList,
    fields::{InputEvent, TextInput},
    settings::{Saved, save},
    tab::{Request, Tab},
    tournament::{PanelsChange, TournamentPanels},
};
use gpui::{AppContext, Context, Entity, EventEmitter, ListOffset, ListState, Window};
use rows::Scroll;
use services::Snapshot;
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    sync::Arc,
};

pub struct TournamentsTab {
    services: Services,
    filters: RegionalList,
    open: OpenCards,
    search: Entity<TextInput>,
    panels: Entity<TournamentPanels>,
    /// As last read.
    views: Vec<RegionalView>,
    players: Vec<Player>,
    /// The histories read for the cards open then.
    history: BTreeMap<i64, Vec<DatedChange>>,
    /// What the filters let through, and the lines it makes.
    shown: Rc<[RegionalView]>,
    rows: Rc<[MonthRow]>,
    scroll: ListState,
    loader: Loader<Self, BTreeSet<i64>, Snapshot>,
}

impl TournamentsTab {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = services.settings.current().view.regionals.clone();
        let search = cx.new(|cx| TextInput::new("tournaments-search", &saved.query, window, cx));
        cx.subscribe(&search, Self::hear_search).detach();
        let open = OpenCards::new(&saved);
        let (prizes, players) = (open.prizes.clone(), open.players.clone());
        let panels = TournamentPanels::new(services.panels.clone(), prizes, players);
        let panels = cx.new(|_| panels.kept_until_read_again());
        cx.subscribe(&panels, Self::hear_panels).detach();
        let (data, image) = (
            Arc::clone(&services.data),
            Arc::clone(&services.panels.image),
        );
        let read = move |expanded: BTreeSet<i64>| Snapshot::read((&*data, &image), &expanded);
        Self {
            filters: RegionalList::new(&saved),
            open,
            search,
            panels,
            views: Vec::new(),
            players: Vec::new(),
            history: BTreeMap::new(),
            shown: Rc::default(),
            rows: Rc::default(),
            scroll: CardList::state(0),
            loader: Loader::new("the tournaments", read, Self::show),
            services,
        }
    }

    fn hear_search(
        &mut self,
        search: Entity<TextInput>,
        event: &InputEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Changed => {
                search.read(cx).text().clone_into(&mut self.filters.query);
                self.arrange(Scroll::Top);
                cx.notify();
            }
            // What was typed stays typed, and filters, even when it can't be saved.
            InputEvent::Submitted | InputEvent::Left => {
                let _told = self.save(cx);
                cx.notify(); // what the window says it keeps is drawn from the settings
            }
        }
    }

    fn hear_panels(
        &mut self,
        panels: Entity<TournamentPanels>,
        change: &PanelsChange,
        cx: &mut Context<Self>,
    ) {
        match change {
            PanelsChange::Opened => {
                let panels = panels.read(cx);
                self.open.prizes.clone_from(panels.open_prizes());
                self.open.players.clone_from(panels.open_players());
                let _told = self.save(cx);
                self.measure_again();
                cx.notify();
            }
            PanelsChange::Reread => self.refresh(cx),
        }
    }

    fn show(&mut self, read: Snapshot, cx: &mut Context<Self>) {
        let settings = self.services.settings.current();
        self.filters
            .regions
            .offer(read.regions, |region| settings.follows_region(region));
        self.filters.types.set_options(read.types);
        // a filter on a deleted player falls back to everything
        let _fell_back = self.filters.going.set_players(&read.players);
        // the going choices written before this read are in it now
        self.panels.update(cx, |panels, _| {
            panels.read_again();
            panels.show_images(read.images);
        });
        self.views = read.views;
        self.players = read.players;
        self.history = read.history;
        self.arrange(Scroll::Stay);
        self.measure_again(); // a history or a player's name may have come
        cx.notify();
    }

    /// Filter the list another way; a change that can't be saved is taken back.
    fn change(&mut self, change: impl FnOnce(&mut RegionalList), cx: &mut Context<Self>) {
        let before = self.filters.clone();
        change(&mut self.filters);
        match self.save(cx) {
            Saved::Yes => self.arrange(Scroll::Top),
            Saved::No => self.filters = before,
        }
        cx.notify();
    }

    /// Open a tournament's change history, or close it; it is read for the card once it is open.
    fn toggle_history(&mut self, regional_id: i64, cx: &mut Context<Self>) {
        let flip = |open: &mut BTreeSet<i64>| {
            if !open.remove(&regional_id) {
                open.insert(regional_id);
            }
        };
        flip(&mut self.open.history);
        if self.save(cx) == Saved::No {
            flip(&mut self.open.history);
            return;
        }
        cx.notify();
        self.refresh(cx);
    }

    /// The filters and open cards as they would be saved now.
    fn saved(&self) -> RegionalFilters {
        let mut saved = self.services.settings.current().view.regionals.clone();
        self.filters.save_into(&mut saved);
        let existing = self
            .loader
            .loaded()
            .then(|| self.views.iter().map(|view| view.id).collect());
        self.open.save_into(&mut saved, existing.as_ref());
        saved
    }

    fn save(&self, cx: &mut Context<Self>) -> Saved {
        let filters = self.saved();
        let settings = &self.services.settings;
        if settings.current().view.regionals == filters {
            return Saved::Yes;
        }
        let change = |settings: &mut Settings| settings.view.regionals.clone_from(&filters);
        save(&**settings, change, cx)
    }

    /// The day it is on this PC.
    fn today(&self) -> jiff::civil::Date {
        local_date(self.services.clock.now())
    }

    /// Lay out what the filters let through.
    fn arrange(&mut self, scroll: Scroll) {
        let today = self.today();
        let home = home_of(&self.services.settings.current());
        let shown = self.filters.shown(&self.views, home, today);
        if *self.shown != *shown {
            self.rows = month_rows(&shown).into();
            self.shown = shown.into();
            self.measure_again();
        }
        if scroll == Scroll::Top {
            self.scroll.scroll_to(ListOffset::default());
        }
    }

    /// A card opened or closed a part, or the cards are others: every height is measured again, where the list was.
    fn measure_again(&self) {
        let top = self.scroll.logical_scroll_top();
        self.scroll.reset(self.rows.len());
        self.scroll.scroll_to(top);
    }
}

impl EventEmitter<Request> for TournamentsTab {}

impl Tab for TournamentsTab {
    /// Reads the tournaments again; the list keeps what it shows until they arrive.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.loader.request(self.open.history.clone(), cx);
    }

    fn save_into(&self, view: &mut ViewState) {
        view.regionals = self.saved();
    }
}
