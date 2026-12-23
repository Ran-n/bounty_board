/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:30.021348
+ Revised: 	2026/12/21 03:12:51.536887
*/

//! The head of a store's page: back to the list, its name and addresses, its facts, whether its events alert, and its
//! favourite, Map and Website buttons.

use super::{card::drawn, words};
use crate::StoresTab;
use bounty_board_check::{
    StoreEventView,
    store_list::{alert_note, store_events, store_summary},
};
use bounty_board_i18n::t;
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{Button, IconButton, SelectableText},
    icons::icon,
    store_event::favourite_store_button,
    style::{ROUND_CARD, TEXT, TITLE, column, row},
    theme::{self, Role},
};
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Styled, Window, div, px,
};
use std::rc::Rc;

impl StoresTab {
    pub(super) fn store_header(&self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let own = self.list.open_store.map(|id| store_events(&self.views, id));
        let own = own.unwrap_or_default();
        let now = self.services.cards.clock.now();
        let (Some(first), Some(summary)) = (own.first(), store_summary(&own, now)) else {
            return div().into_any_element(); // laid out anew before it is drawn again
        };
        let first = Rc::new((*first).clone());
        let (palette, words) = (theme::active(cx), words());
        let addresses = summary.addresses.iter().enumerate().map(|(at, address)| {
            let address = SelectableText::new(format!("store-address-{at}"), address.clone());
            div()
                .text_size(px(TEXT))
                .text_color(palette.fg_dim)
                .child(address)
        });
        let facts = words.store_facts(&summary);
        let facts = facts.iter().enumerate();
        let facts = facts.map(|(at, label)| drawn(format!("store-fact-{at}"), label, cx));
        let stores = &self.services.cards.settings.current().stores;
        let note = words.alert_note(&alert_note(stores, &first));
        let note = div()
            .text_size(px(TEXT))
            .text_color(palette.fg_dim)
            .child(note);
        column()
            .gap(px(6.0))
            .p(px(14.0))
            .rounded(px(ROUND_CARD))
            .bg(palette.surface)
            .border_1()
            .border_color(palette.outline)
            .child(store_title(&first, cx))
            .children(addresses)
            .child(row().flex_wrap().gap(px(6.0)).children(facts))
            .child(note.located("store-alerts"))
            .child(self.store_actions(&first, cx))
            .located("store-header")
            .into_any_element()
    }

    /// Its favourite button, and Map and Website once for all its events.
    fn store_actions(&self, first: &Rc<StoreEventView>, cx: &mut Context<Self>) -> Div {
        let store_id = first.event.store_id;
        let favourite = favourite_store_button(
            "store-favourite",
            first.favourite,
            cx.listener(move |tab, _, _, cx| tab.toggle_favourite(store_id, cx)),
        );
        let shown = Rc::clone(first);
        let on_map = Button::new("store-map", t("card.map"))
            .quiet()
            .icon(Icon::MapOutlined)
            .on_click(cx.listener(move |tab, _, _, cx| tab.show_on_map(&shown, cx)));
        let website = store_website(first).map(|site| {
            let site = site.to_owned();
            Button::new("store-website", t("card.website"))
                .quiet()
                .icon(Icon::Link)
                .on_click(cx.listener(move |tab, _, _, cx| tab.open(&site, cx)))
        });
        row()
            .flex_wrap()
            .gap(px(6.0))
            .child(favourite)
            .child(on_map)
            .children(website)
    }
}

/// The store's website, which its page has a button for: none when TCG+ gave none.
pub(crate) fn store_website(first: &StoreEventView) -> Option<&str> {
    let site = first.event.store_link.as_str();
    (!site.is_empty()).then_some(site)
}

/// Back to the list, and the store's name: its mark in the accent colour when it is a favourite.
fn store_title(first: &StoreEventView, cx: &Context<StoresTab>) -> Div {
    let palette = theme::active(cx);
    let mark = if first.favourite {
        palette.ink(Role::Accent)
    } else {
        palette.fg_dim
    };
    let back = IconButton::new("store-back", Icon::ArrowBack, t("stores.back"))
        .on_click(cx.listener(|tab, _, _, cx| tab.open_store(None, cx)));
    let name = SelectableText::new("store-name", first.event.store_name.clone());
    let name = div()
        .flex_1()
        .min_w_0()
        .text_size(px(TITLE))
        .font_weight(FontWeight::BOLD)
        .child(name);
    row()
        .gap(px(8.0))
        .child(back)
        .child(icon(Icon::Storefront, 24.0, mark))
        .child(name)
}
