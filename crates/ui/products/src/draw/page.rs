/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:59:24.603547
+ Revised: 	2026/12/20 14:59:24.603547
*/

//! One product's page: its pictures, and beside them (under them where there is no room) its badges, release date and
//! price, what its own page says, and what changed.

use super::{badges_of, gallery::gallery_is_wide};
use crate::ProductsTab;
use bounty_board_check::{
    ProductView,
    product_card::{PROBLEM_LENGTH, release_text},
};
use bounty_board_core::{clock::local_date, words::shorten};
use bounty_board_i18n::{shared, t, t_with};
use bounty_board_products::ProductDetails;
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{Button, IconButton, ScrollArea, SelectableText, section_title, spinner},
    history::history_panel,
    links,
    style::{TEXT, TINY, TITLE, column, note, row},
    theme::{self, Role},
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, ParentElement, Styled, Window, div, px,
};
use std::sync::Arc;

/// The room the page leaves the scroll bar.
const BAR: f32 = 14.0;
/// Pictures and details side by side, in twelfths of the page.
const SIDES: (u16, u16) = (5, 7);
/// The page's description, and the price.
const LEAD: f32 = 14.0;
const PRICE: f32 = 16.0;

impl ProductsTab {
    pub(super) fn product_page(
        &self,
        view: &ProductView,
        window: &Window,
        cx: &Context<Self>,
    ) -> ScrollArea {
        let (gallery, details) = (self.gallery(view, cx), self.details(view, cx));
        let body = if gallery_is_wide(self.open.zoom(), window) {
            column().gap(px(16.0)).child(gallery).child(details)
        } else {
            let sides = div().grid().grid_cols(SIDES.0 + SIDES.1).items_start();
            sides
                .gap(px(20.0))
                .child(gallery.col_span(SIDES.0))
                .child(details.col_span(SIDES.1))
        };
        let page = column()
            .pr(px(BAR))
            .gap(px(12.0))
            .child(page_header(view, cx))
            .child(body);
        ScrollArea::new("product-page", &self.page_scroll).child(page)
    }

    fn details(&self, view: &ProductView, cx: &Context<Self>) -> Div {
        let (product, now) = (&view.product, self.services.clock.now());
        let price = if product.price.is_empty() {
            t("products.no_price")
        } else {
            product.price.clone()
        };
        let price = div()
            .text_size(px(PRICE))
            .font_weight(FontWeight::SEMIBOLD)
            .child(price);
        let badges = badges_of("product-badge", (view, now), cx);
        let release = release_text(product.release_date, local_date(now), shared());
        let release = div().text_size(px(LEAD)).child(release);
        let parts = column()
            .min_w_0()
            .gap(px(10.0))
            .child(row().flex_wrap().gap(px(6.0)).children(badges))
            .child(release.text_color(theme::active(cx).fg_dim))
            .child(price)
            .children(self.own_page(&product.link, cx))
            .child(self.link(&product.link));
        match &self.history {
            Some((id, changes)) if *id == view.id && !changes.is_empty() => parts
                .child(section_title(&t("card.history"), cx))
                .child(history_panel("product-history", changes, cx)),
            _ => parts,
        }
    }

    /// What the product's own page says; that it is being read, or why it couldn't be.
    fn own_page(&self, link: &str, cx: &Context<Self>) -> Vec<AnyElement> {
        if let Some(details) = self.pages.details(link) {
            return said(details, cx);
        }
        let palette = theme::active(cx);
        let told = match self.pages.problem(link) {
            Some(problem) => {
                let error = shorten(&problem, PROBLEM_LENGTH);
                let words = t_with("products.details_failed", &[("error", &error)]);
                div().text_color(palette.ink(Role::Danger)).child(words)
            }
            None => row()
                .gap_2()
                .child(spinner(14.0, palette.fg_dim, cx))
                .child(note(t("products.loading"), cx).text_size(px(TEXT))),
        };
        vec![told.located("product-own-page").into_any_element()]
    }

    /// "Product page", which opens it in the browser.
    fn link(&self, link: &str) -> Div {
        let (browsers, url) = (Arc::clone(&self.services.browsers), link.to_owned());
        let open = Button::new("product-link", t("products.product_page"))
            .primary()
            .icon(Icon::OpenInNew)
            .tooltip(url.clone())
            .on_click(move |_, _, cx| links::open(&browsers, &url, cx));
        row().child(open)
    }
}

/// The way back to the list, and the product's title.
fn page_header(view: &ProductView, cx: &Context<ProductsTab>) -> Div {
    let back = IconButton::new("product-back", Icon::ArrowBack, t("products.back"));
    let back = back.on_click(cx.listener(|tab, _, _, cx| tab.open_product(None, cx)));
    let title = SelectableText::new("product-title", view.product.title.clone());
    let title = div()
        .flex_1()
        .min_w_0()
        .text_size(px(TITLE))
        .line_height(px(TITLE * 1.35))
        .font_weight(FontWeight::BOLD)
        .child(title);
    row().gap_2().child(back).child(title)
}

/// The page's description, its facts, then its fine print.
fn said(details: &ProductDetails, cx: &App) -> Vec<AnyElement> {
    let lead = details.lead.iter().enumerate().map(|(at, line)| {
        let line = SelectableText::new(format!("product-lead-{at}"), line.clone());
        div().text_size(px(LEAD)).child(line)
    });
    let facts = details.facts.iter().enumerate();
    let facts = facts.map(|(at, (label, value))| {
        let value = SelectableText::new(format!("product-fact-{at}"), value.clone());
        let fact = column().gap(px(2.0)).child(section_title(label, cx));
        fact.child(value)
    });
    let notes = details.notes.iter().enumerate();
    let notes =
        notes.map(|(at, line)| SelectableText::new(format!("product-note-{at}"), line.clone()));
    let notes = (!details.notes.is_empty()).then(|| {
        column()
            .gap(px(2.0))
            .text_size(px(TINY))
            .line_height(px(TINY * 1.4))
            .text_color(theme::active(cx).fg_dim)
            .children(notes)
    });
    let parts = lead.chain(facts).chain(notes);
    parts.map(IntoElement::into_any_element).collect()
}
