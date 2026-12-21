/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.641029
+ Revised: 	2026/12/21 03:12:51.336284
*/

//! The Stores tab: store events near home from Bandai TCG+, by day, each card with the store (a star on favourites),
//! when, where, the badges, a chip per player signed in to TCG+ to enter them and the event's details from TCG+ (the
//! shared `store_event` cards). A click on a store's name opens its page in place of the list: its addresses, its
//! facts, whether its events alert, its favourite button and all its events.
//!
//! The search, the registered filter, the type menu, "Favourites only", "Show past", the radius, the open store and the
//! open histories are remembered between runs. The radius slider lists the events as it moves; letting go of it past
//! the area searched last searches TCG+ again at once. What is listed and in which words is
//! `bounty_board_check::store_list`'s; here it is read ([`services`]), drawn (`draw`) and kept.

mod arrange;
mod draw;
#[cfg(feature = "test-driver")]
mod inspect;
mod radius;
pub mod services;
#[cfg(test)]
mod tests;

pub use services::{FromModel, Services, StoresData};

use arrange::Arranged;
use bounty_board_check::{
    StoreEventView,
    board::DatedChange,
    store_list::{RadiusSlider, StoreList},
};
use bounty_board_settings::{Settings, ViewState};
use bounty_board_ui_shared::{
    Loader,
    favourites::toggle_favourite_store,
    fields::{InputEvent, TextInput},
    links,
    settings::{Saved, save},
    store_event::{EntryActions, EntryAsk, EventDetails},
    tab::{MapTarget, Request, Tab},
};
use gpui::{AppContext, Context, Entity, EventEmitter, ListOffset, ListState, Window};
use services::{Asked, Snapshot};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub struct StoresTab {
    services: Services,
    list: StoreList,
    search: Entity<TextInput>,
    slider: RadiusSlider,
    /// As last read.
    views: Vec<StoreEventView>,
    /// The changes of the events whose history is open, as last read.
    history: BTreeMap<i64, Vec<DatedChange>>,
    arranged: Arranged,
    /// Whether TCG+ is being searched.
    searching: bool,
    entries: Entity<EntryActions>,
    details: Entity<EventDetails>,
    scroll: ListState,
    /// Where the list was when a store's page opened in its place.
    list_top: Option<ListOffset>,
    loader: Loader<Self, Asked, Snapshot>,
}

impl StoresTab {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = services.cards.settings.current();
        let list = StoreList::new(&saved.view.stores);
        let search = cx.new(|cx| TextInput::new("stores-search", &list.query, window, cx));
        cx.subscribe(&search, Self::hear_search).detach();
        let entries = cx.new(|cx| EntryActions::new(services.cards.clone(), window, cx));
        let details = cx.new(|cx| EventDetails::new(services.cards.clone(), cx));
        cx.subscribe(&entries, |tab, _, _: &EntryAsk, cx| tab.refresh(cx))
            .detach();
        // Who is entered where decides what the registered filter lets through.
        cx.observe(&entries, |tab, _, cx| tab.arrange(cx)).detach();
        let (data, players) = (
            Arc::clone(&services.data),
            Arc::clone(&services.cards.entries),
        );
        let load = move |asked| Snapshot::read(&*data, &*players, asked);
        Self {
            list,
            search,
            slider: RadiusSlider::new(&saved),
            views: Vec::new(),
            history: BTreeMap::new(),
            arranged: Arranged::default(),
            searching: false,
            entries,
            details,
            scroll: bounty_board_ui_shared::controls::CardList::state(0),
            list_top: None,
            loader: Loader::new("the store events", load, Self::show),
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
                search.read(cx).text().clone_into(&mut self.list.query);
                self.arrange(cx);
            }
            // What was typed stays typed, and filters, even when it can't be saved.
            InputEvent::Submitted | InputEvent::Left => {
                let _told = self.save(cx);
            }
        }
    }

    /// Read the events at the radius the slider is on, with the histories open.
    fn request(&mut self, cx: &mut Context<Self>) {
        let asked = (self.slider.km(), self.list.history_open.clone());
        self.loader.request(asked, cx);
    }

    fn show(&mut self, read: Snapshot, cx: &mut Context<Self>) {
        self.views = read.views;
        self.history = read.history;
        self.entries
            .update(cx, |entries, cx| entries.apply(read.players, cx));
        self.arrange(cx);
    }

    /// Filter another way; a change that can't be saved is taken back.
    fn change(&mut self, change: impl FnOnce(&mut StoreList), cx: &mut Context<Self>) {
        let before = self.list.clone();
        change(&mut self.list);
        if self.save(cx) == Saved::No {
            self.list = before;
        }
        self.arrange(cx);
    }

    /// The events listed, once they were read: what open histories are kept for.
    fn listed(&self) -> Option<BTreeSet<i64>> {
        let ids = self.views.iter().map(|view| view.event.id);
        self.loader.loaded().then(|| ids.collect())
    }

    fn save(&self, cx: &mut Context<Self>) -> Saved {
        let settings = Arc::clone(&self.services.cards.settings);
        let (listed, list) = (self.listed(), &self.list);
        let mut filters = settings.current().view.stores.clone();
        list.save_into(&mut filters, listed.as_ref());
        if settings.current().view.stores == filters {
            return Saved::Yes;
        }
        let change =
            |settings: &mut Settings| list.save_into(&mut settings.view.stores, listed.as_ref());
        save(&*settings, change, cx)
    }

    /// Show a store's page in place of the list (`None`: back to the list, where it was left).
    fn open_store(&mut self, store_id: Option<i64>, cx: &mut Context<Self>) {
        let top = match store_id {
            Some(_) => {
                self.list_top = Some(self.scroll.logical_scroll_top());
                ListOffset::default()
            }
            None => self.list_top.take().unwrap_or_default(),
        };
        self.arranged.scroll_to(top);
        self.list.open_store = store_id;
        let _told = self.save(cx);
        self.arrange(cx);
    }

    /// Open or close a card's history; one that can't be saved is taken back, as a filter is.
    fn toggle_history(&mut self, event_id: i64, cx: &mut Context<Self>) {
        self.list.toggle_history(event_id);
        if self.save(cx) == Saved::No {
            self.list.toggle_history(event_id);
            return;
        }
        self.arrange(cx);
        self.request(cx); // the card's history is read for it, once it is shown open
    }

    fn toggle_favourite(&mut self, store_id: i64, cx: &mut Context<Self>) {
        let data = Arc::clone(&self.services.data);
        let toggle = move |id| data.toggle_favourite(id);
        if toggle_favourite_store(store_id, toggle, cx) == Saved::Yes {
            self.request(cx);
        }
    }

    /// The app's Map tab on the event's store; Google Maps when TCG+ gave no coordinates.
    fn show_on_map(&mut self, view: &StoreEventView, cx: &mut Context<Self>) {
        let event = &view.event;
        cx.emit(Request::ShowOnMap(MapTarget::Store {
            id: event.store_id,
            located: event.coordinates.is_some(),
            address: event.address.clone(),
        }));
    }

    fn open(&self, url: &str, cx: &mut Context<Self>) {
        links::open(&self.services.cards.browsers, url, cx);
    }
}

impl EventEmitter<Request> for StoresTab {}

impl Tab for StoresTab {
    /// Reads the events (at the radius now chosen) and who is signed in; the list keeps what it shows until they
    /// arrive.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.slider = RadiusSlider::new(&self.services.cards.settings.current());
        self.searching = self.services.data.searching();
        self.request(cx);
        cx.notify();
    }

    fn save_into(&self, view: &mut ViewState) {
        self.list
            .save_into(&mut view.stores, self.listed().as_ref());
    }
}
