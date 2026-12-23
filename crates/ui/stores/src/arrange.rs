/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:29.710812
+ Revised: 	2026/12/23 15:00:29.907820
*/

//! What the filters let through, laid out as rows: the list by day, or the open store's page. It is laid out again after
//! every read, change of a filter and entry, never while it is drawn; the cards' details are read for what it shows.

use crate::StoresTab;
use bounty_board_check::{
    StoreEventView,
    list_controls::Pick,
    store_list::{Nothing, StoreRow, list_rows, store_events, store_rows},
};
use gpui::{Context, ListOffset};
use std::{
    collections::{BTreeSet, HashMap},
    rc::Rc,
};

pub(crate) type Row = StoreRow<Rc<StoreEventView>>;

/// As last laid out.
#[derive(Default)]
pub(crate) struct Arranged {
    pub(crate) rows: Rc<[Row]>,
    /// How many cards the list shows (not a store's page).
    pub(crate) shown: usize,
    /// How many events of each type the other filters leave.
    pub(crate) counts: HashMap<String, usize>,
    /// Why the list shows nothing, when it doesn't.
    pub(crate) nothing: Option<Nothing>,
    /// Where the list goes once it is laid out again: a store's page from its top, the list back where it was left.
    scroll_to: Option<ListOffset>,
}

impl Arranged {
    pub(crate) fn scroll_to(&mut self, top: ListOffset) {
        self.scroll_to = Some(top);
    }
}

/// What a layout found, before it is kept.
struct Laid {
    rows: Vec<Row>,
    /// The events of the cards, to read their details for.
    cards: Vec<Rc<StoreEventView>>,
    shown: usize,
    counts: HashMap<String, usize>,
    nothing: Option<Nothing>,
}

impl StoresTab {
    /// Lay out what the filters let through, and read what its cards show of TCG+.
    pub(crate) fn arrange(&mut self, cx: &mut Context<Self>) {
        if !self.loader.loaded() {
            return; // the loading state stays until the first read is shown
        }
        self.searching = self.services.data.searching();
        let entries = self.entries.read(cx);
        let (players, unknown) = (entries.players().to_vec(), entries.players_unknown());
        // A credential store that can't be read right now signs nobody out: the filter stays as it was.
        if !unknown && self.list.registered.set_players(&players) == Pick::FellBack {
            let _told = self.save(cx); // the player is signed out or gone: back to every event, and remembered so
        }
        self.list.offer_types_of(&self.views);
        let laid = self.lay_out(cx);
        let now = self.services.cards.clock.now();
        self.details.update(cx, |details, cx| {
            details.load_open(laid.cards.iter().map(|view| view.event.id), cx);
            details.load_counts(laid.cards.iter().map(|view| &**view), now, cx);
        });
        self.keep(laid);
        cx.notify();
    }

    fn lay_out(&mut self, cx: &Context<Self>) -> Laid {
        let now = self.services.cards.clock.now();
        let entries = self.entries.read(cx);
        let entered =
            |event_id: i64, players: &BTreeSet<i64>| entries.entered_by(event_id, players);
        let own = self.list.open_store.map(|id| store_events(&self.views, id));
        let own = own.filter(|own| !own.is_empty());
        if own.is_none() {
            self.list.open_store = None; // no longer listed near home: back to the list
        }
        let counts = self.list.type_counts(&self.views, now, &entered);
        let shown = self.list.shown(&self.views, now, &entered);
        let (rows, cards) = match &own {
            Some(own) => (store_rows(own, now), own.clone()),
            None => (list_rows(&shown), shown.clone()),
        };
        let nothing = (own.is_none() && shown.is_empty()).then(|| {
            let settings = self.services.cards.settings.current();
            let km = self.slider.km();
            self.list
                .nothing_shown((&self.views, now), &entered, (&settings, km))
        });
        let held = |view: &StoreEventView| Rc::new(view.clone());
        Laid {
            rows: rows.into_iter().map(|row| row.map(held)).collect(),
            cards: cards.into_iter().map(held).collect(),
            shown: shown.len(),
            counts,
            nothing,
        }
    }

    fn keep(&mut self, laid: Laid) {
        let arranged = &mut self.arranged;
        (arranged.shown, arranged.counts, arranged.nothing) =
            (laid.shown, laid.counts, laid.nothing);
        if *arranged.rows != *laid.rows {
            arranged.rows = laid.rows.into();
            let top = self.scroll.logical_scroll_top();
            self.scroll.reset(arranged.rows.len());
            self.scroll.scroll_to(top);
        }
        if let Some(top) = arranged.scroll_to.take() {
            self.scroll.scroll_to(top);
        }
    }
}
