/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:59:24.972872
+ Revised: 	2026/12/20 15:32:16.419769
*/

//! The products as tiles, every one of the same size whatever its title or badges.

use super::{GAP, badges_of};
use crate::{ProductsTab, listing::Row};
use bounty_board_check::{CardRow, ProductView, product_card::release_text};
use bounty_board_core::clock::local_date;
use bounty_board_i18n::{shared, t, t_with};
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{CardList, Clamped, Tile, empty_state, loading_state, section_title},
    icon,
    pictures::Picture,
    style::{ROUND, TEXT, column, row},
    theme,
};
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, div, px,
};

/// The room a tile gives its picture.
const PICTURE_HEIGHT: f32 = 220.0;
/// One line of badges: those that don't fit in it are on the product's page only.
const BADGES_HEIGHT: f32 = 21.0;
const TITLE: f32 = 14.0;
const TITLE_LINES: u8 = 2;
const TILE_HEIGHT: f32 = 374.0;

/// The title of a group, with how many tiles it has.
pub(crate) fn group_title(key: &str, count: usize) -> String {
    format!("{} · {count}", t(key))
}

/// What a picture shows, in words.
pub(super) fn picture_label(view: &ProductView) -> String {
    t_with("picture.product_of", &[("name", &view.product.title)])
}

/// What stands where a product without any picture would show it.
pub(super) fn no_picture(id: String, size: f32, cx: &App) -> impl IntoElement + use<> {
    let mark = icon(Icon::Inventory2Outlined, size, theme::active(cx).fg_dim);
    let place = div().size_full().flex().items_center().justify_center();
    place.child(mark).located(id)
}

impl ProductsTab {
    pub(super) fn tiles(&self, cx: &Context<Self>) -> AnyElement {
        if !self.loader.loaded() {
            return loading_state(cx).into_any_element();
        }
        if self.grid.rows.is_empty() {
            let nothing = empty_state(self.nothing_shown(), Icon::Inventory2Outlined, cx);
            return nothing
                .text_center()
                .located("products-nothing")
                .into_any_element();
        }
        let tab = cx.entity();
        let list = CardList::new("products-list", &self.grid.scroll, move |at, _, cx| {
            let shown = tab.read(cx);
            let drawn = match shown.grid.rows.get(at) {
                Some(row) => shown.row(&tab, row, cx),
                None => div(), // the list is about to be laid out anew
            };
            drawn.pb(px(GAP)).into_any_element()
        });
        list.into_any_element()
    }

    fn row(&self, tab: &Entity<Self>, row: &Row, cx: &App) -> Div {
        match row {
            CardRow::Title(group, count) => {
                div().child(section_title(&group_title(group.key(), *count), cx))
            }
            CardRow::Cards(products) => div()
                .w_full()
                .grid()
                .grid_cols(u16::try_from(self.grid.columns).unwrap_or(1))
                .gap(px(GAP))
                .children(products.iter().map(|view| self.tile(tab, view, cx))),
        }
    }

    /// One tile; a click opens the product's page.
    fn tile(&self, tab: &Entity<Self>, view: &ProductView, cx: &App) -> Tile {
        let (id, product) = (view.id, &view.product);
        let name = format!("product-{id}");
        let now = self.services.clock.now();
        let dim = theme::active(cx).fg_dim;
        let badges = badges_of(&format!("{name}-badge"), (view, now), cx);
        let price = if product.price.is_empty() {
            line(t("products.no_price")).text_color(dim)
        } else {
            line(product.price.clone())
        };
        let release = release_text(product.release_date, local_date(now), shared());
        let content = column()
            .h(px(TILE_HEIGHT))
            .p(px(12.0))
            .gap(px(6.0))
            .child(self.tile_picture(&name, view, cx))
            .child(badges_line(badges))
            .child(title(product.title.clone()))
            .child(line(release).text_color(dim))
            .child(price);
        let tab = tab.clone();
        Tile::new(name, content)
            .tooltip(product.title.clone())
            .on_click(move |_, _, cx| tab.update(cx, |tab, cx| tab.open_product(Some(id), cx)))
    }

    fn tile_picture(&self, name: &str, view: &ProductView, cx: &App) -> Div {
        let image = &view.product.image;
        let shown = if image.is_empty() {
            no_picture(format!("{name}-no-picture"), 48.0, cx).into_any_element()
        } else {
            let id = format!("{name}-picture");
            let picture = Picture::new(id, &self.image(image), picture_label(view));
            picture.labelled_outside().into_any_element()
        };
        div()
            .flex_none()
            .h(px(PICTURE_HEIGHT))
            .p(px(8.0))
            .rounded(px(ROUND))
            .bg(theme::active(cx).surface_high)
            .child(shown)
    }
}

/// As many whole badges as fit in one line.
fn badges_line(badges: Vec<AnyElement>) -> Div {
    let line = row().flex_none().flex_wrap().gap(px(6.0));
    line.h(px(BADGES_HEIGHT)).overflow_hidden().children(badges)
}

/// A title on two lines at most, with the room of two.
fn title(text: String) -> Div {
    let line = TITLE * 1.4;
    div()
        .flex_none()
        .h(px(line * f32::from(TITLE_LINES)))
        .text_size(px(TITLE))
        .line_height(px(line))
        .font_weight(FontWeight::SEMIBOLD)
        .child(Clamped::new(text, TITLE_LINES.into()))
}

/// One line; longer text ends in "…", so every tile stays as tall as the others.
fn line(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_size(px(TEXT))
        .child(Clamped::new(text, 1))
}
