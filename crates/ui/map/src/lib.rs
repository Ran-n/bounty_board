/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.612915
+ Revised: 	2026/12/23 17:52:37.536278
*/

//! The Map tab: upcoming tournaments and, on a chip, store events as pins on a quiet basemap that follows the theme,
//! with home, and a side panel for the venue picked.
//!
//! What it shows and why is `bounty_board_map`'s: the venues and their words, the pins of a zoom, the tab's choices
//! ([`MapChoices`]), the camera and the tiles in sight. Here they are read ([`services`]), drawn (`draw`), moved
//! (`camera`, `stage`) and acted on (`actions`). The tab moves its camera itself: a drag, the wheel, the zoom buttons,
//! a focus and "Show every pin"; the chips only change the pins. "Pick on map" in Settings opens it picking home: the
//! next click on the map sets it.

mod actions;
mod camera;
mod draw;
#[cfg(feature = "test-driver")]
mod inspect;
mod keys;
pub mod services;
mod stage;
#[cfg(test)]
mod tests;
mod tiles;

pub use services::{FromModel, MapData, Services};

use bounty_board_check::{RegionalView, StoreEventView};
use bounty_board_core::{clock::local_date, geo::Coordinates, words::remembered};
use bounty_board_map::{Ident, MapChoices, Read, Shown};
use bounty_board_players::Player;
use bounty_board_settings::{Settings, ViewState, view_state::MapFilters};
use bounty_board_ui_shared::{
    Loader,
    settings::{Saved, save},
    store_event::{EntryActions, EntryAsk, EventDetails},
    tab::{MapTarget, Request, Tab},
    tournament::{PanelsChange, TournamentPanels},
};
use gpui::{AppContext, Context, Entity, EventEmitter, FocusHandle, ScrollHandle, Window};
use services::{Snapshot, StoresWanted};
use stage::Stage;
use std::{collections::BTreeSet, sync::Arc};
use tiles::Tiles;

/// The log target of this crate.
const TARGET: &str = "bounty_board::map";

pub struct MapTab {
    services: Services,
    choices: MapChoices,
    /// Every tournament as last read, whatever the chips say.
    views: Vec<RegionalView>,
    /// The store events as last read; `None` while no read of them was needed.
    store_views: Option<Vec<StoreEventView>>,
    /// The saved players as last read, for the panels.
    players: Vec<Player>,
    /// What the choices leave on the map, from what was read last.
    shown: Shown,
    stage: Stage,
    tiles: Tiles,
    panels: Entity<TournamentPanels>,
    entries: Entity<EntryActions>,
    details: Entity<EventDetails>,
    /// The tournaments whose prize table, and those whose players' strip, are open in the panel, as the panels last
    /// said.
    open: (BTreeSet<i64>, BTreeSet<i64>),
    /// Whether the tiles' credits are unfolded.
    credits_open: bool,
    panel_scroll: ScrollHandle,
    /// The keyboard's place on the map, one stop of Tab.
    keyboard: FocusHandle,
    /// The venue whose pin the arrow keys gave the ring; none: the map itself has it.
    ringed: Option<Ident>,
    loader: Loader<Self, StoresWanted, Snapshot>,
}

impl MapTab {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = services.settings.current().view.map.clone();
        let panels = cx.new(|_| {
            TournamentPanels::new(
                services.panels.clone(),
                saved.prizes_open.iter().copied(),
                saved.players_open.iter().copied(),
            )
            .kept_until_read_again()
        });
        cx.subscribe(&panels, Self::hear_panels).detach();
        let store_events = services.store_events.clone();
        let entries = cx.new(|cx| EntryActions::new(store_events.clone(), window, cx));
        cx.subscribe(&entries, |tab, _, _: &EntryAsk, cx| tab.refresh(cx))
            .detach();
        let details = cx.new(|cx| EventDetails::new(store_events, cx));
        let read = services.clone();
        let load = move |stores_wanted| Snapshot::read(&read, stores_wanted);
        Self {
            choices: MapChoices::from_saved(&saved),
            views: Vec::new(),
            store_views: None,
            players: Vec::new(),
            shown: Shown::default(),
            stage: Stage::default(),
            tiles: Tiles::new(Arc::clone(&services.tiles)),
            panels,
            entries,
            details,
            open: (
                saved.prizes_open.iter().copied().collect(),
                saved.players_open.iter().copied().collect(),
            ),
            credits_open: false,
            panel_scroll: ScrollHandle::new(),
            keyboard: cx.focus_handle().tab_stop(true),
            ringed: None,
            loader: Loader::new("the map", load, Self::show),
            services,
        }
    }

    /// Look at the tournament or store a Map button is about (it has coordinates), and open its panel, whatever the
    /// chips say; the window opens the tab next, which reads its data.
    pub fn focus(&mut self, target: &MapTarget, cx: &mut Context<Self>) {
        let venue = match target {
            MapTarget::Tournament { id, .. } => Ident::Event(*id),
            MapTarget::Store { id, .. } => Ident::Store(*id),
        };
        self.choices.focus_on(venue);
        cx.notify();
    }

    /// The next click on the map sets home. Only sets the state, as [`Self::focus`]: the window opens the tab next.
    pub fn pick_home(&mut self, cx: &mut Context<Self>) {
        self.choices.picking = true;
        tracing::info!(target: TARGET, "home pick on the map started");
        cx.notify();
    }

    /// Reads the tournaments, the store events (when shown or focused) and who is signed in; the map keeps what it
    /// shows until they arrive.
    fn request(&mut self, cx: &mut Context<Self>) {
        let stores = if self.choices.stores_wanted() {
            StoresWanted::Yes
        } else {
            StoresWanted::No
        };
        self.loader.request(stores, cx);
    }

    fn show(&mut self, read: Snapshot, cx: &mut Context<Self>) {
        self.views = read.views;
        self.store_views = read.store_views;
        self.players = read.players;
        self.panels.update(cx, |panels, _| {
            panels.read_again();
            panels.show_images(read.images);
        });
        self.choices.types.set_options(read.types);
        self.choices.regions.set_options(read.regions);
        self.entries
            .update(cx, |entries, cx| entries.apply(read.entry, cx));
        self.lay_out(cx);
        if std::mem::take(&mut self.choices.move_pending)
            && let Some(point) = self.choices.focus_point(&self.shown)
        {
            self.look_at(point, cx);
        }
        self.frame_once();
    }

    /// What the choices leave on the map, after any of them or the data changed; what is gone lets go of its panel.
    fn lay_out(&mut self, cx: &mut Context<Self>) {
        let now = self.services.clock.now();
        let read = Read {
            views: &self.views,
            store_views: self.store_views.as_deref(),
            today: local_date(now),
            now,
        };
        self.shown = self.choices.shown(&read);
        if self.loader.loaded() {
            self.choices.settle(&self.shown);
        }
        if self.choices.stores_wanted() && self.store_views.is_none() {
            self.request(cx); // drawn with the store events once they are read
        }
        self.read_store_details(cx);
        cx.notify();
    }

    /// The pages of the events in the store panel: those left open, and every one's players-in count.
    fn read_store_details(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.open_store().cloned() else {
            return;
        };
        let now = self.services.clock.now();
        self.details.update(cx, |details, cx| {
            details.load_open(store.iter().map(|view| view.event.id), cx);
            details.load_counts(&store, now, cx);
        });
    }

    /// The store whose panel is open.
    fn open_store(&self) -> Option<&Vec<StoreEventView>> {
        self.choices
            .selected_store
            .and_then(|id| self.shown.store(id))
    }

    /// Where home is, when it is set.
    fn home(&self) -> Option<Coordinates> {
        let point = self.services.settings.current().home.point()?;
        Some(Coordinates::new(point.0, point.1))
    }

    /// Puts what this tab remembers in `saved`.
    fn remember_in(&self, saved: &mut MapFilters) {
        self.choices.save_into(saved);
        let existing: Option<BTreeSet<i64>> = self
            .loader
            .loaded()
            .then(|| self.views.iter().map(|view| view.id).collect());
        saved.prizes_open = remembered(self.open.0.iter().copied(), existing.as_ref());
        saved.players_open = remembered(self.open.1.iter().copied(), existing.as_ref());
    }

    /// Saves what this tab remembers, when it changed.
    fn save(&self, cx: &mut Context<Self>) -> Saved {
        let settings = &self.services.settings;
        let now = settings.current();
        let mut filters = now.view.map.clone();
        self.remember_in(&mut filters);
        if now.view.map == filters {
            return Saved::Yes;
        }
        let change = |settings: &mut Settings| settings.view.map.clone_from(&filters);
        save(&**settings, change, cx)
    }

    fn hear_panels(
        &mut self,
        _: Entity<TournamentPanels>,
        change: &PanelsChange,
        cx: &mut Context<Self>,
    ) {
        match change {
            PanelsChange::Opened => {
                let panels = self.panels.read(cx);
                self.open = (panels.open_prizes().clone(), panels.open_players().clone());
                // A refusal is told as a message; the panel stays as it is drawn.
                let _ = self.save(cx);
                cx.notify();
            }
            PanelsChange::Reread => self.refresh(cx),
        }
    }
}

impl EventEmitter<Request> for MapTab {}

impl Tab for MapTab {
    /// Reads everything again; the map keeps what it shows until it arrives.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.request(cx);
        cx.notify();
    }

    /// The chips, the panel and its parts open, the camera and a shared pin's list.
    fn save_into(&self, view: &mut ViewState) {
        self.remember_in(&mut view.map);
    }
}
