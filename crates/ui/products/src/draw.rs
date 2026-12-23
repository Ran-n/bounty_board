/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:59:23.879081
+ Revised: 	2026/12/20 15:32:16.281784
*/

//! How the tab looks: the filters over the tiles, or the open product's page in their place.

mod gallery;
mod page;
mod tiles;

use crate::ProductsTab;
use bounty_board_check::{
    CardBadge, ProductReading, ProductView, Tone, list_controls::ListOrder,
    product_card::product_badges, product_list::product_count,
};
use bounty_board_core::{clock::local_date, option_filter::Toggle, words::words};
use bounty_board_i18n::{shared, t};
use bounty_board_products::products::category_label;
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{Button, ChipFilter, Switch, badge, hinted, order_button, role_badge, spinner, tag},
    fields::search_field,
    style::{SMALL, column, note, row},
    theme::{self, Role},
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use jiff::Timestamp;

#[cfg(feature = "test-driver")]
pub(crate) use tiles::group_title;

/// The room between tiles, side by side and one under the other.
const GAP: f32 = 10.0;
/// The least the search box is wide; what is beside it goes to another line before it gets smaller.
const SEARCH: f32 = 200.0;

impl ProductsTab {
    /// The line under the filters: what is being read, what went wrong, or when the list was read.
    pub(crate) fn status(&self) -> (String, Tone) {
        let reading = ProductReading {
            under_way: self.under_way,
            problem: self.services.data.problem(), // asked each time: it is worded in the language in use
            last_read: self.last_read,
        };
        reading.status(self.services.clock.now(), &words())
    }

    pub(crate) fn count(&self) -> String {
        product_count(self.shown(), self.products.len(), shared())
    }

    fn filters(&self, cx: &Context<Self>) -> Div {
        let order = self.list.order;
        let order = order_button("products-order", "products", order, icon_of(order));
        let order = order.on_click(cx.listener(|tab, _, _, cx| {
            tab.change(|list| list.order.switch(), cx);
        }));
        let upcoming = Switch::new(
            "products-upcoming",
            t("products.upcoming_only"),
            self.list.upcoming_only,
        );
        let upcoming = upcoming.on_change(cx.listener(|tab, on: &bool, _, cx| {
            let on = *on;
            tab.change(|list| list.upcoming_only = on, cx);
        }));
        let check = Button::new("products-check", t("products.check"))
            .primary()
            .icon(Icon::Refresh)
            .tooltip(t("products.check_tip"))
            .enabled(!self.under_way)
            .on_click(cx.listener(|tab, _, _, cx| tab.check_now(cx)));
        let search = search_field(&self.search, t("products.search"));
        row()
            .flex_wrap()
            .gap(px(GAP))
            .child(div().flex_1().min_w(px(SEARCH)).child(search))
            .child(order)
            .child(upcoming)
            .child(check)
    }

    fn categories(&self, cx: &Context<Self>) -> Div {
        let chips = ChipFilter::new("products-category", &self.list.categories, category_label);
        let chips = chips.on_toggle(cx.listener(|tab, key: &str, _, cx| {
            tab.change(|list| list.categories.toggle(Toggle::of(key)), cx);
        }));
        let count = self.loader.loaded().then(|| note(self.count(), cx));
        row()
            .gap(px(GAP))
            .child(div().flex_1().min_w_0().child(chips))
            .children(count.map(Styled::flex_none))
    }

    fn status_line(&self, cx: &Context<Self>) -> Div {
        let palette = theme::active(cx);
        let (text, tone) = self.status();
        let color = match tone {
            Tone::Quiet => palette.fg_dim,
            Tone::Notice => palette.ink(Role::Changed),
            Tone::Wrong => palette.ink(Role::Danger),
        };
        let reading = self.under_way;
        let mark = reading.then(|| div().flex_none().child(spinner(14.0, palette.fg_dim, cx)));
        row()
            .gap(px(6.0))
            .min_h(px(SMALL * 1.4)) // there before the first read too, so nothing moves with it
            .children(mark)
            .child(note(text, cx).min_w_0().text_color(color))
    }
}

/// A product's badges as they are at `now`, called `<id>-0`, `<id>-1`… where they have a hint.
fn badges_of(id: &str, (view, now): (&ProductView, Timestamp), cx: &App) -> Vec<AnyElement> {
    let badges = product_badges(view, now, local_date(now));
    let badges = badges.iter().enumerate();
    badges
        .map(|(at, badge)| drawn(format!("{id}-{at}"), badge, cx))
        .collect()
}

fn drawn(id: String, shown: &CardBadge, cx: &App) -> AnyElement {
    let (text, hint) = shown.words(&words());
    let label = match shown {
        CardBadge::Removed(_) => role_badge(text, Role::Removed, cx),
        CardBadge::New(_) => role_badge(text, Role::New, cx),
        CardBadge::Changed(_) => role_badge(text, Role::Changed, cx),
        CardBadge::Countdown(_) => role_badge(text, Role::Soon, cx),
        CardBadge::Category(_) => tag(text, cx),
        CardBadge::Other(_) => badge(text, cx),
    };
    match hint {
        Some(hint) => hinted(id.clone(), label, hint)
            .located(id)
            .into_any_element(),
        None => label.into_any_element(),
    }
}

fn icon_of(order: ListOrder) -> Icon {
    match order.current() {
        "coming_soon" => Icon::EventOutlined,
        _ => Icon::NewReleasesOutlined,
    }
}

impl Render for ProductsTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = column().size_full().gap(px(GAP));
        if let Some(view) = self.opened() {
            return tab.child(self.product_page(view, window, cx));
        }
        tab.child(self.filters(cx))
            .child(self.categories(cx))
            .child(self.status_line(cx))
            .child(self.tiles(cx))
    }
}
