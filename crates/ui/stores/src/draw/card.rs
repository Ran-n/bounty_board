/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:29.862537
+ Revised: 	2026/12/21 05:08:37.291992
*/

//! A store event's card: its store (which opens the store's page), when and where, its badges, the players' entries,
//! its buttons, its details from TCG+ and its history.

use super::words;
use crate::StoresTab;
use bounty_board_check::{
    StoreEventView,
    board::DatedChange,
    store_list::{Label, Look},
};
use bounty_board_core::clock::local_date;
use bounty_board_i18n::t;
use bounty_board_ui_shared::{
    Icon, Located,
    cards::{date_block, event_card, faded},
    controls::{Button, SelectableText, Tile, badge, hinted, role_badge},
    history::history_panel,
    icons::icon,
    store_event::store_badges,
    style::{HEADING, ICON, TEXT, column, row},
    theme::{self, Role},
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, ParentElement, Styled, div, px,
};
use jiff::Timestamp;
use std::rc::Rc;

/// What a card shows of its store: drawn from this, and told to the tests from it.
pub(crate) struct StoreShown<'v> {
    /// The store's name, which opens its page; none on a store's page, whose head says it.
    pub(crate) name: Option<&'v str>,
    /// A star beside the name: the store is a favourite.
    pub(crate) star: bool,
    /// The store's website, for the card's Website button; on a store's page the head has it once.
    pub(crate) website: Option<&'v str>,
}

/// How a card of an event is drawn, beside its words: drawn from this, and told to the tests from it.
#[derive(Clone, Copy)]
pub(crate) struct CardShown {
    /// Cancelled, gone from TCG+ or over: the whole card is dimmed.
    pub(crate) faded: bool,
    /// "Open in TCG+" can be clicked: TCG+ still has the event.
    pub(crate) tcg_plus: bool,
    /// The card has a History button: the event changed since it was first seen.
    pub(crate) history: bool,
}

/// How the card of `view` is drawn at `now`.
pub(crate) fn card_shown(view: &StoreEventView, now: Timestamp) -> CardShown {
    CardShown {
        faded: is_crossed(view) || view.is_past(now),
        tcg_plus: view.removed_at.is_none(),
        history: view.last_changed_at.is_some(),
    }
}

impl StoresTab {
    /// What the card of `view` shows of its store, here.
    pub(crate) fn store_shown<'v>(&self, view: &'v StoreEventView) -> StoreShown<'v> {
        let (event, on_list) = (&view.event, self.list.open_store.is_none());
        let website =
            (on_list && !event.store_link.is_empty()).then_some(event.store_link.as_str());
        StoreShown {
            name: on_list.then_some(event.store_name.as_str()),
            star: on_list && view.favourite,
            website,
        }
    }

    /// The card of `view`; on a store's page it leads with the event itself, the store being the page's header.
    pub(super) fn card(&self, view: &Rc<StoreEventView>, cx: &mut Context<Self>) -> AnyElement {
        let (event, now) = (&view.event, self.services.cards.clock.now());
        let store = self.store_shown(view);
        let heading = if store.name.is_some() {
            self.card_heading(view, &store, cx)
        } else {
            event_heading(view, cx)
        };
        let entry = self
            .entries
            .update(cx, |entries, cx| entries.row(view, now, cx));
        let details = self.details.clone();
        let habits = self
            .entries
            .update(cx, |entries, cx| entries.habits(view, cx));
        let panel = details.update(cx, |details, cx| details.panel(view, habits, cx));
        let body = column()
            .gap(px(3.0))
            .child(heading)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(self.badges(view, cx)),
            )
            .children(entry)
            .child(self.actions(view, cx))
            .children(panel)
            .children(self.history_of(view, cx));
        let date = date_block(event.starts_at.day().to_string(), words().month(event), cx);
        let card = event_card(date, body, cx);
        let card = if card_shown(view, now).faded {
            faded(card)
        } else {
            card
        };
        card.located(format!("event-{}", event.id))
            .into_any_element()
    }

    /// The store as `store` says, opening its page, with a star when it is a favourite; then when and where.
    fn card_heading(
        &self,
        view: &Rc<StoreEventView>,
        store: &StoreShown<'_>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (event, palette) = (&view.event, theme::active(cx));
        let name = div()
            .text_size(px(16.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(store.name.unwrap_or_default().to_owned());
        let star = store.star.then(|| {
            let id = format!("event-{}-star", event.id);
            let star = div().child(icon(Icon::Star, ICON, palette.ink(Role::Accent)));
            hinted(id.clone(), star, t("stores.favourite")).located(id)
        });
        let link = row()
            .flex_wrap()
            .gap(px(6.0))
            .child(icon(Icon::StorefrontOutlined, ICON, palette.fg_dim))
            .child(crossed_out(name, view))
            .children(star)
            .child(icon(Icon::ChevronRight, ICON, palette.fg_dim))
            .located(format!("store-{}-words", event.id));
        let store_id = event.store_id;
        let link = Tile::new(format!("store-{}", event.id), link)
            .plain()
            .tooltip(t("stores.details_tip"))
            .on_click(cx.listener(move |tab, _, _, cx| tab.open_store(Some(store_id), cx)));
        let dim = |text: AnyElement| {
            div()
                .text_size(px(TEXT))
                .text_color(palette.fg_dim)
                .child(text)
        };
        let when = format!("{} · {}", words().starts(event), event.series);
        let address =
            SelectableText::new(format!("event-{}-address", event.id), event.address.clone());
        column()
            .items_start()
            .child(link)
            .child(dim(when.into_any_element()))
            .child(dim(address.into_any_element()))
    }

    /// Removed, cancelled, new, changed, how soon, the registration, the type, then the fee, players and lottery (the
    /// shared part), then how far.
    fn badges(&self, view: &StoreEventView, cx: &App) -> Vec<AnyElement> {
        let (event, words) = (&view.event, words());
        let now = self.services.cards.clock.now();
        let remind = self
            .services
            .cards
            .settings
            .current()
            .stores
            .remind_days_before;
        let lead = words.lead_badges(view, (now, local_date(now)), remind);
        let lead = lead.iter().enumerate();
        let lead = lead.map(|(at, label)| drawn(format!("event-{}-tag-{at}", event.id), label, cx));
        let distance = words.distance_badge(view.distance_km);
        let distance =
            distance.map(|label| drawn(format!("event-{}-distance", event.id), &label, cx));
        lead.chain(store_badges(&self.details, event, cx))
            .chain(distance)
            .collect()
    }

    fn actions(&self, view: &Rc<StoreEventView>, cx: &mut Context<Self>) -> Div {
        let (event, id) = (&view.event, view.event.id);
        let shown = card_shown(view, self.services.cards.clock.now());
        let link = event.link();
        let tcg_plus = Button::new(format!("event-{id}-tcg-plus"), t("card.open_in_tcg_plus"))
            .icon(Icon::OpenInNew)
            .enabled(shown.tcg_plus)
            .tooltip(t("card.tcg_plus_tip"))
            .on_click(cx.listener(move |tab, _, _, cx| tab.open(&link, cx)));
        let details = self
            .details
            .update(cx, |details, cx| details.button(view, cx));
        let in_store = self.list.open_store.is_some();
        let on_map = (!in_store).then(|| {
            let shown = Rc::clone(view);
            Button::new(format!("event-{id}-map"), t("card.map"))
                .quiet()
                .icon(Icon::MapOutlined)
                .on_click(cx.listener(move |tab, _, _, cx| tab.show_on_map(&shown, cx)))
        });
        let website = self.store_shown(view).website.map(|site| {
            let site = site.to_owned();
            Button::new(format!("event-{id}-website"), t("card.website"))
                .quiet()
                .icon(Icon::Link)
                .on_click(cx.listener(move |tab, _, _, cx| tab.open(&site, cx)))
        });
        let history = shown.history.then(|| self.history_button(id, cx));
        row()
            .flex_wrap()
            .gap(px(2.0))
            .child(tcg_plus)
            .child(details)
            .children(on_map)
            .children(website)
            .children(history)
    }

    fn history_button(&self, event_id: i64, cx: &Context<Self>) -> Button {
        Button::new(
            format!("event-{event_id}-history"),
            self.history_words(event_id),
        )
        .quiet()
        .icon(Icon::History)
        .on_click(cx.listener(move |tab, _, _, cx| tab.toggle_history(event_id, cx)))
    }

    /// "History", or "Hide history" while it is shown.
    pub(crate) fn history_words(&self, event_id: i64) -> String {
        if self.history_shown(event_id).is_some() {
            t("card.hide_history")
        } else {
            t("card.history")
        }
    }

    /// The event's changes, when its history is open and they were read.
    pub(crate) fn history_shown(&self, event_id: i64) -> Option<&[DatedChange]> {
        let open = self.list.history_open.contains(&event_id);
        open.then(|| self.history.get(&event_id).map(Vec::as_slice))
            .flatten()
    }

    fn history_of(&self, view: &StoreEventView, cx: &App) -> Option<Div> {
        let id = view.event.id;
        let history = self.history_shown(id)?;
        Some(history_panel(format!("event-{id}-changes"), history, cx))
    }
}

/// Whether the event is cancelled or gone from TCG+.
fn is_crossed(view: &StoreEventView) -> bool {
    view.removed_at.is_some() || view.event.cancelled
}

/// Struck through, for an event that is cancelled or gone.
fn crossed_out(text: Div, view: &StoreEventView) -> Div {
    if is_crossed(view) {
        text.line_through()
    } else {
        text
    }
}

/// A badge of the tab's own, called `id`, with its hint when it has one.
pub(crate) fn drawn(id: String, label: &Label, cx: &App) -> AnyElement {
    let text = label.text.clone();
    let shown = match label.look {
        Look::Plain => badge(text, cx),
        Look::New => role_badge(text, Role::New, cx),
        Look::Changed => role_badge(text, Role::Changed, cx),
        Look::Info => role_badge(text, Role::Info, cx),
        Look::Soon => role_badge(text, Role::Soon, cx),
        Look::Removed => role_badge(text, Role::Removed, cx),
    };
    match label.hint.clone() {
        Some(hint) => hinted(id.clone(), shown, hint)
            .located(id)
            .into_any_element(),
        None => shown.located(id).into_any_element(),
    }
}

/// On a store's page, the card leads with the event's series and when it starts.
fn event_heading(view: &StoreEventView, cx: &App) -> Div {
    let event = &view.event;
    let series = div()
        .text_size(px(HEADING))
        .font_weight(FontWeight::SEMIBOLD)
        .child(event.series.clone());
    let when = div()
        .text_size(px(TEXT))
        .text_color(theme::active(cx).fg_dim)
        .child(words().starts(event));
    column().child(crossed_out(series, view)).child(when)
}
