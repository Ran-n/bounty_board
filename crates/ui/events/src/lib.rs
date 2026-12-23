/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.493101
+ Revised: 	2026/12/20 16:31:46.916260
*/

//! The All events tab: every event page of the official list, as cards, in one of two orders. The filters, the order and
//! the search are remembered between runs. What is listed and in which order is `bounty_board_check::event_list`'s; here
//! it is read ([`services`]), drawn (`draw`) and kept.

mod draw;
#[cfg(feature = "test-driver")]
mod inspect;
pub mod services;
#[cfg(test)]
mod tests;

pub use services::{EventsData, FromModel, Services};

use bounty_board_check::{CardRow, EventGroup, EventList, card_rows, columns_for};
use bounty_board_core::{clock::local_date, tracking::TrackedPage};
use bounty_board_i18n::t;
use bounty_board_settings::ViewState;
use bounty_board_ui_shared::{
    Loader,
    controls::CardList,
    fields::{InputEvent, TextInput},
    settings::{Saved, save},
    tab::{Request, Tab},
};
use gpui::{AppContext, Context, Entity, EventEmitter, ListState, Window};
use std::{rc::Rc, sync::Arc};

/// How many cards stand side by side from a width of the window on; one below them.
const COLUMNS: [(f32, usize); 2] = [(768.0, 2), (1200.0, 3)];

type Row = CardRow<EventGroup, TrackedPage>;

/// Where the list is scrolled to once it holds other cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scroll {
    /// The user asked for another list: from its top.
    Top,
    /// The same list, read again.
    Stay,
}

pub struct EventsTab {
    services: Services,
    list: EventList,
    search: Entity<TextInput>,
    /// As last read.
    pages: Vec<TrackedPage>,
    /// What of them is shown.
    rows: Rc<[Row]>,
    columns: usize,
    scroll: ListState,
    loader: Loader<Self, (), Vec<TrackedPage>>,
}

impl EventsTab {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let list = EventList::new(&services.settings.current().view.events);
        let search = cx.new(|cx| TextInput::new("events-search", &list.query, window, cx));
        cx.subscribe(&search, Self::hear_search).detach();
        cx.observe_window_bounds(window, |tab, window, cx| {
            tab.fit(f32::from(window.viewport_size().width), cx);
        })
        .detach();
        let data = Arc::clone(&services.data);
        Self {
            list,
            search,
            pages: Vec::new(),
            rows: Rc::default(),
            columns: columns_for(f32::from(window.viewport_size().width), &COLUMNS),
            scroll: CardList::state(0),
            loader: Loader::new("the events", move |()| data.pages(), Self::show),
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
                self.arrange(Scroll::Top);
                cx.notify();
            }
            // What was typed stays typed, and filters, even when it can't be saved.
            InputEvent::Submitted | InputEvent::Left => {
                let _told = self.save(cx);
            }
        }
    }

    /// The window is `width` wide now.
    fn fit(&mut self, width: f32, cx: &mut Context<Self>) {
        let columns = columns_for(width, &COLUMNS);
        if columns != self.columns {
            self.columns = columns;
            self.arrange(Scroll::Stay);
            cx.notify();
        }
    }

    fn show(&mut self, pages: Vec<TrackedPage>, cx: &mut Context<Self>) {
        self.list.offer_levels_of(&pages);
        self.pages = pages;
        self.arrange(Scroll::Stay);
        cx.notify();
    }

    /// Filter or order the list another way; a change that can't be saved is taken back.
    fn change(&mut self, change: impl FnOnce(&mut EventList), cx: &mut Context<Self>) {
        let before = self.list.clone();
        change(&mut self.list);
        match self.save(cx) {
            Saved::Yes => self.arrange(Scroll::Top),
            Saved::No => self.list = before,
        }
        cx.notify();
    }

    fn save(&self, cx: &mut Context<Self>) -> Saved {
        let (settings, filters) = (&self.services.settings, self.list.saved());
        if settings.current().view.events == filters {
            return Saved::Yes;
        }
        let change = |settings: &mut bounty_board_settings::Settings| {
            settings.view.events.clone_from(&filters);
        };
        save(&**settings, change, cx)
    }

    /// Lay out what the filters let through.
    fn arrange(&mut self, scroll: Scroll) {
        let today = local_date(self.services.clock.now());
        let rows = card_rows(self.list.groups(&self.pages, today), self.columns);
        let same = *self.rows == *rows;
        if !same {
            self.rows = rows.into();
            let top = self.scroll.logical_scroll_top();
            self.scroll.reset(self.rows.len());
            self.scroll.scroll_to(top);
        }
        if scroll == Scroll::Top {
            self.scroll.scroll_to(gpui::ListOffset::default());
        }
    }

    /// What stands in for the list when no card is shown.
    fn nothing_shown(&self) -> String {
        if self.pages.is_empty() {
            t("events.empty")
        } else {
            t("events.no_match")
        }
    }
}

impl EventEmitter<Request> for EventsTab {}

impl Tab for EventsTab {
    /// Reads the event pages again; the list keeps what it shows until they arrive.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.loader.request((), cx);
    }

    fn save_into(&self, view: &mut ViewState) {
        view.events = self.list.saved();
    }
}
