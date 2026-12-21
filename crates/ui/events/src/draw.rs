/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:48:08.476291
+ Revised: 	2026/12/20 16:31:47.501449
*/

//! How the tab looks: the filters, and under them the cards.

use crate::{EventsTab, Row};
use bounty_board_check::{CardBadge, CardRow, event_badges, list_controls::ListOrder};
use bounty_board_core::{option_filter::Toggle, tracking::TrackedPage, words::words};
use bounty_board_i18n::t;
use bounty_board_settings::Browsers;
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{
        CardList, ChipFilter, Switch, Tile, badge, empty_state, hinted, loading_state,
        order_button, role_badge, section_title,
    },
    fields::search_field,
    links,
    style::{column, heading, note, row},
    theme::Role,
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use jiff::Timestamp;
use std::sync::Arc;

/// The room between cards, side by side and one under the other.
const GAP: f32 = 10.0;
/// The least the search box is wide; what is beside it goes to another line before it gets smaller.
const SEARCH: f32 = 200.0;
/// What is left of a removed event's colours.
const GONE: f32 = 0.5;

impl EventsTab {
    fn filters(&self, cx: &Context<Self>) -> Div {
        let search = search_field(&self.search, t("events.search"));
        let order = order_button(
            "events-order",
            "events",
            self.list.order,
            icon_of(self.list.order),
        );
        let order = order.on_click(cx.listener(|tab, _, _, cx| {
            tab.change(|list| list.order.switch(), cx);
        }));
        let removed = Switch::new(
            "events-removed",
            t("filter.show_removed"),
            self.list.show_removed,
        );
        let removed = removed.on_change(cx.listener(|tab, on: &bool, _, cx| {
            let on = *on;
            tab.change(|list| list.show_removed = on, cx);
        }));
        row()
            .flex_wrap()
            .gap(px(GAP))
            .child(div().flex_1().min_w(px(SEARCH)).child(search))
            .child(order)
            .child(removed)
    }

    fn levels(&self, cx: &Context<Self>) -> ChipFilter {
        let name = |level: &str| t(&format!("events.level_{level}"));
        ChipFilter::new("events-level", &self.list.levels, name).on_toggle(cx.listener(
            |tab, key: &str, _, cx| {
                tab.change(|list| list.levels.toggle(Toggle::of(key)), cx);
            },
        ))
    }

    fn cards(&self, cx: &Context<Self>) -> AnyElement {
        if !self.loader.loaded() {
            return loading_state(cx).into_any_element();
        }
        if self.rows.is_empty() {
            let nothing = empty_state(self.nothing_shown(), Icon::InboxOutlined, cx);
            return nothing.located("events-nothing").into_any_element();
        }
        let (rows, columns) = (self.rows.clone(), self.columns);
        let shown = Shown {
            now: self.services.clock.now(),
            browsers: Arc::clone(&self.services.browsers),
        };
        let list = CardList::new("events-list", &self.scroll, move |at, _, cx| {
            let drawn = match rows.get(at) {
                Some(row) => shown.row(row, columns, cx),
                None => div(), // the list is about to be laid out anew
            };
            drawn.pb(px(GAP)).into_any_element()
        });
        list.into_any_element()
    }
}

fn icon_of(order: ListOrder) -> Icon {
    match order.current() {
        "soon" => Icon::EventOutlined,
        _ => Icon::NewReleasesOutlined,
    }
}

impl Render for EventsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        column()
            .size_full()
            .gap(px(GAP))
            .child(self.filters(cx))
            .child(self.levels(cx))
            .child(self.cards(cx))
    }
}

/// The title of a group, with how many cards it has.
pub(crate) fn group_title(key: &str, count: usize) -> String {
    format!("{} · {count}", t(key))
}

/// What the cards need beside their pages.
struct Shown {
    now: Timestamp,
    browsers: Arc<Browsers>,
}

impl Shown {
    fn row(&self, row: &Row, columns: usize, cx: &App) -> Div {
        match row {
            CardRow::Title(group, count) => {
                div().child(section_title(&group_title(group.key(), *count), cx))
            }
            CardRow::Cards(pages) => div()
                .w_full()
                .grid()
                .grid_cols(u16::try_from(columns).unwrap_or(1))
                .gap(px(GAP))
                .children(pages.iter().map(|page| self.card(page, cx))),
        }
    }

    /// A card, which opens its page in the browser.
    fn card(&self, tracked: &TrackedPage, cx: &App) -> Div {
        let page = &tracked.page;
        let badges = event_badges(tracked, self.now);
        let badges = badges.iter().enumerate();
        let badges = badges.map(|(at, badge)| drawn(format!("event-{}-{at}", page.url), badge, cx));
        let content = column()
            .gap(px(4.0))
            .p(px(14.0))
            .child(row().flex_wrap().gap(px(6.0)).children(badges))
            .child(heading(page.title.clone()))
            .child(note(page.period.clone(), cx));
        let (browsers, url) = (Arc::clone(&self.browsers), page.url.clone());
        let tile = Tile::new(format!("event-{url}"), content)
            .tooltip(url.clone())
            .on_click(move |_, _, cx| links::open(&browsers, &url, cx));
        let gone = tracked.removed_at.is_some();
        // A grid of one, so the card fills it: those side by side are equally tall.
        div()
            .grid()
            .min_w_0()
            .opacity(if gone { GONE } else { 1.0 })
            .child(tile)
    }
}

fn drawn(id: String, shown: &CardBadge, cx: &App) -> AnyElement {
    let (text, hint) = shown.words(&words());
    let label = match shown {
        CardBadge::Removed(_) => role_badge(text, Role::Removed, cx),
        CardBadge::New(_) => role_badge(text, Role::New, cx),
        CardBadge::Changed(_) => role_badge(text, Role::Changed, cx),
        _ => badge(text, cx),
    };
    match hint {
        Some(hint) => hinted(id.clone(), label, hint)
            .located(id)
            .into_any_element(),
        None => label.into_any_element(),
    }
}
