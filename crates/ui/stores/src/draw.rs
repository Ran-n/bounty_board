/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:30.255426
+ Revised: 	2026/12/21 05:09:46.357358
*/

//! How the tab looks: the filters over the store events by day, or a store's page in their place.

mod card;
mod store_page;

// What the UI tests are told (`inspect`) is drawn by the same functions.
#[cfg(feature = "test-driver")]
pub(crate) use card::card_shown;
#[cfg(feature = "test-driver")]
pub(crate) use store_page::store_website;

use crate::{StoresTab, arrange::Row};
use bounty_board_check::store_list::{StoreRow, StoreWords};
use bounty_board_core::{clock::local_date, option_filter::Toggle};
use bounty_board_i18n::{shared, t};
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{
        CardList, CheckMenu, PlayerFilterWords, Switch, empty_state, loading_state, player_filter,
        section_title, spinner,
    },
    fields::search_field,
    style::{SMALL, column, note, row},
    theme,
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use jiff::tz::TimeZone;

/// The room between cards, and between the filters.
pub(crate) const GAP: f32 = 10.0;
/// The least the search box is wide, its hint whole in every language; what is beside it goes to another line before
/// it gets smaller.
const SEARCH: f32 = 300.0;
/// How wide the registered filter is.
const REGISTERED: f32 = 240.0;

/// The words of the language in use, on this PC's clock.
pub(crate) fn words() -> StoreWords<'static> {
    StoreWords::new(shared(), TimeZone::system())
}

/// A store event type as shown.
pub(crate) fn kind_label(kind: &str) -> String {
    words().kind(kind)
}

/// How the registered filter words its picks.
pub(crate) fn registered_words() -> PlayerFilterWords {
    PlayerFilterWords {
        everything: t("entry.filter.all"),
        anyone: t("entry.filter.anyone"),
        tooltip: t("entry.filter.tip"),
        needs_players: t("entry.filter.needs_players"),
    }
}

impl StoresTab {
    /// The filters are shown until the first read is (as is the loading state), then unless a store's page is open:
    /// a saved store's page is only known once its events are.
    pub(crate) fn filters_shown(&self) -> bool {
        !self.loader.loaded() || self.list.open_store.is_none()
    }

    fn filters(&self, words: &StoreWords<'_>, cx: &Context<Self>) -> Div {
        let search = search_field(&self.search, t("stores.search"));
        let registered = player_filter(
            "stores-registered",
            &self.list.registered,
            registered_words(),
        );
        let registered =
            registered
                .width(REGISTERED)
                .on_pick(cx.listener(|tab, key: &str, _, cx| {
                    let key = key.to_owned();
                    tab.change(|list| list.registered.pick(&key), cx);
                }));
        let types = CheckMenu::new(
            "stores-type",
            t("filter.type"),
            &self.list.types,
            kind_label,
        )
        .counts(&self.arranged.counts)
        .tooltip(t("badge.event_type"))
        .on_toggle(cx.listener(|tab, key: &str, _, cx| {
            tab.change(|list| list.types.toggle(Toggle::of(key)), cx);
        }));
        let first = row()
            .flex_wrap()
            .gap(px(8.0))
            .child(div().flex_1().min_w(px(SEARCH)).child(search))
            .child(registered)
            .child(types);
        column()
            .gap(px(GAP))
            .child(first)
            .child(self.switches(words, cx))
    }

    /// The switches, the radius, and what is going on.
    fn switches(&self, words: &StoreWords<'_>, cx: &Context<Self>) -> Div {
        let favourites = Switch::new(
            "stores-favourites",
            t("filter.favourites_only"),
            self.list.favourites_only,
        )
        .on_change(cx.listener(|tab, on: &bool, _, cx| {
            let on = *on;
            tab.change(|list| list.favourites_only = on, cx);
        }));
        let past = Switch::new("stores-past", t("filter.show_past"), self.list.show_past)
            .on_change(cx.listener(|tab, on: &bool, _, cx| {
                let on = *on;
                tab.change(|list| list.show_past = on, cx);
            }));
        row()
            .flex_wrap()
            .gap(px(GAP))
            .child(favourites)
            .child(past)
            .child(self.radius(words, cx))
            .child(self.status(words, cx))
    }

    /// "Searching TCG+…" and the count, at the row's right end, on its last line when it wraps. The searching words
    /// keep their room while TCG+ isn't searched, so the count and the list under it never move when a search starts
    /// or ends.
    fn status(&self, words: &StoreWords<'_>, cx: &Context<Self>) -> Div {
        let dim = theme::active(cx).fg_dim;
        let spinning = self.searching.then(|| spinner(14.0, dim, cx));
        let searching = row()
            .flex_none()
            .gap(px(6.0))
            .child(div().flex_none().size(px(14.0)).children(spinning))
            .child(div().text_size(px(SMALL)).child(t("stores.searching")));
        let searching = if self.searching {
            searching.located("stores-searching").into_any_element()
        } else {
            searching.invisible().into_any_element()
        };
        let count = self.loader.loaded().then(|| {
            let count = words.count(self.arranged.shown, self.views.len());
            note(count, cx).flex_none().located("stores-count")
        });
        row()
            .flex_grow()
            .justify_end()
            .gap(px(GAP))
            .child(searching)
            .children(count)
    }

    fn list(&self, cx: &Context<Self>) -> AnyElement {
        if !self.loader.loaded() {
            return loading_state(cx).into_any_element();
        }
        if let Some(nothing) = self.arranged.nothing {
            let nothing = empty_state(words().nothing(nothing), Icon::StorefrontOutlined, cx);
            return nothing.located("stores-nothing").into_any_element();
        }
        let (rows, tab) = (self.arranged.rows.clone(), cx.entity());
        let list = CardList::new("stores-list", &self.scroll, move |at, window, cx| {
            let drawn = match rows.get(at) {
                Some(row) => tab.update(cx, |tab, cx| tab.row(row, window, cx)),
                None => div().into_any_element(), // the list is about to be laid out anew
            };
            div()
                .pr(px(12.0))
                .pb(px(GAP))
                .child(drawn)
                .into_any_element()
        });
        list.into_any_element()
    }

    fn row(&self, row: &Row, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let today = local_date(self.services.cards.clock.now());
        let title = |text: &str, cx: &App| div().pt(px(8.0)).child(section_title(text, cx));
        match row {
            StoreRow::Header => self.store_header(window, cx),
            StoreRow::Day(day) => title(&words().day_title(*day, today), cx).into_any_element(),
            StoreRow::PastEvents => title(&t("stores.past_events"), cx).into_any_element(),
            StoreRow::NoneUpcoming => {
                let none = empty_state(t("stores.none_upcoming"), Icon::EventBusyOutlined, cx);
                none.located("store-none-upcoming").into_any_element()
            }
            StoreRow::Card(view) => self.card(view, cx),
        }
    }
}

impl Render for StoresTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = words();
        column()
            .size_full()
            .gap(px(GAP))
            .children(self.filters_shown().then(|| self.filters(&words, cx)))
            .child(self.list(cx))
    }
}
