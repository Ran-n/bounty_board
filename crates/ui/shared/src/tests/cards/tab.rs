/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:36.096815
+ Revised: 	2026/12/20 15:29:36.096815
*/

//! A tab that lists store events with the shared cards, as the Stores tab does: it reads who is signed in, hands it to
//! the entries, has the details read what its cards need, and reads everything again when the entries ask.

use super::made_up::World;
use crate::{
    Located,
    cards::{date_block, event_card},
    controls::ScrollArea,
    store_event::{EntryActions, EntryAsk, EventDetails, favourite_store_button, store_badges},
    style::{SMALL, column, row},
    theme,
};
use bounty_board_check::StoreEventView;
use bounty_board_core::clock::Clock;
use gpui::{
    AppContext, Context, Div, Entity, FontWeight, IntoElement, ParentElement, Render, ScrollHandle,
    Styled, Window, div, px,
};
use serde_json::{Value, json};
use std::rc::Rc;

pub struct StoreCards {
    pub world: Rc<World>,
    pub entries: Entity<EntryActions>,
    pub details: Entity<EventDetails>,
    views: Vec<StoreEventView>,
    scroll: ScrollHandle,
}

impl StoreCards {
    pub fn new(world: &Rc<World>, window: &Window, cx: &mut Context<Self>) -> Self {
        let services = world.services.clone();
        let entries = cx.new(|cx| EntryActions::new(services.clone(), window, cx));
        let details = cx.new(|cx| EventDetails::new(services, cx));
        cx.subscribe(&entries, |tab, _, _: &EntryAsk, cx| tab.refresh(cx))
            .detach();
        let mut tab = Self {
            world: Rc::clone(world),
            entries,
            details,
            views: Vec::new(),
            scroll: ScrollHandle::new(),
        };
        tab.refresh(cx);
        tab
    }

    /// Read everything again.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.views = self.world.views();
        let found = self.world.services.entries.signed_in_players();
        let found = found.expect("the players");
        self.entries
            .update(cx, |entries, cx| entries.apply(found, cx));
        let now = self.world.clock.now();
        let views = &self.views;
        self.details.update(cx, |details, cx| {
            details.load_open(views.iter().map(|view| view.event.id), cx);
            details.load_counts(views, now, cx);
        });
        cx.notify();
    }

    fn view(&self, event_id: i64) -> &StoreEventView {
        let mut views = self.views.iter();
        views
            .find(|view| view.event.id == event_id)
            .expect("an event that is listed")
    }

    /// The event's entry row as a person reads it.
    pub fn entry(&self, event_id: i64, cx: &gpui::App) -> Value {
        let entries = self.entries.read(cx);
        entries.told(self.view(event_id), self.world.clock.now())
    }

    /// The event's badges and open details as a person reads them.
    pub fn detail(&self, event_id: i64, cx: &gpui::App) -> Value {
        self.details.read(cx).told(self.view(event_id))
    }

    /// Whether a request or a read is under way.
    pub fn is_working(&self, cx: &gpui::App) -> bool {
        let busy = |view: &StoreEventView| {
            let entry = self.entry(view.event.id, cx);
            let chips = entry["chips"].as_array().is_some_and(|chips| {
                let mut chips = chips.iter();
                chips.any(|chip| chip["busy"] == true)
            });
            let reading = self.detail(view.event.id, cx)["reading"] == true;
            chips || entry["busy"] == true || reading
        };
        self.views.iter().any(busy)
    }

    pub fn told(&self, cx: &gpui::App) -> Value {
        let card = |view: &StoreEventView| {
            let id = view.event.id;
            let told = json!({"entry": self.entry(id, cx), "details": self.detail(id, cx)});
            (id.to_string(), told)
        };
        let cards: serde_json::Map<String, Value> = self.views.iter().map(card).collect();
        json!({"cards": cards, "working": self.is_working(cx)})
    }

    fn card(&self, view: &StoreEventView, cx: &mut Context<Self>) -> Div {
        let (event, now) = (&view.event, self.world.clock.now());
        let badges = store_badges(&self.details, event, cx);
        let entry = self
            .entries
            .update(cx, |entries, cx| entries.row(view, now, cx));
        let details = self
            .details
            .update(cx, |details, cx| details.button(view, cx));
        let star = favourite_store_button(
            format!("store-{}-favourite", event.id),
            view.favourite,
            |_, _, _| {},
        );
        let habits = self
            .entries
            .update(cx, |entries, cx| entries.habits(view, cx));
        let panel = self
            .details
            .update(cx, |details, cx| details.panel(view, habits, cx));
        let dim = theme::active(cx).fg_dim;
        let series = div()
            .text_size(px(SMALL))
            .text_color(dim)
            .child(event.series.clone());
        let store = div()
            .font_weight(FontWeight::BOLD)
            .child(event.store_name.clone());
        let body = column()
            .gap(px(6.0))
            .child(store)
            .child(series)
            .child(row().flex_wrap().gap(px(6.0)).children(badges))
            .children(entry)
            .child(row().flex_wrap().gap(px(6.0)).child(details).child(star))
            .children(panel);
        let starts = event.starts_at.datetime();
        let at = format!("{:02}:{:02}", starts.hour(), starts.minute());
        let date = date_block(starts.day().to_string(), at, cx);
        event_card(date, body, cx)
    }
}

impl Render for StoreCards {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let views = self.views.clone();
        let cards = views.iter().map(|view| {
            let card = self.card(view, cx);
            card.located(format!("event-{}", view.event.id))
        });
        let cards: Vec<_> = cards.collect();
        let cards = column().gap(px(10.0)).p(px(16.0)).children(cards);
        column()
            .size_full()
            .child(ScrollArea::new("cards", &self.scroll).child(cards))
    }
}
