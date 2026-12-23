/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.236651
+ Revised: 	2026/12/21 02:55:58.766688
*/

//! A store's panel (the Python app's `map_stores.store_panel`): the store, its address and favourite button, its
//! distance and website, then each of its upcoming events with its badges, its players' entries, "Open in TCG+" and
//! the details TCG+ shows.

use super::panel::{divider, header};
use crate::MapTab;
use bounty_board_check::StoreEventView;
use bounty_board_core::{clock::local_date, words::words};
use bounty_board_i18n::t;
use bounty_board_map::store_places::{StorePlace, event_day};
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{Button, SelectableText, badge, hinted, role_badge},
    store_event::{favourite_store_button, store_badges},
    style::{SMALL, TEXT, column, row},
    theme::{self, Role},
};
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Styled, Window, div, px,
};

impl MapTab {
    pub(crate) fn store_panel(
        &self,
        place: &StorePlace,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let first = &place[0];
        let store = &first.event;
        let store_id = store.store_id;
        let close = cx.listener(|tab, _, _, cx| tab.select(None, cx));
        let address = div()
            .text_size(px(SMALL))
            .text_color(theme::active(cx).fg_dim)
            .child(SelectableText::new(
                format!("store-{store_id}-address"),
                store.address.clone(),
            ));
        let star = favourite_store_button(
            format!("store-{store_id}-favourite"),
            first.favourite,
            cx.listener(move |tab, _, _, cx| tab.toggle_favourite(store_id, cx)),
        );
        let mut body = column()
            .gap(px(6.0))
            .child(header(store.store_name.clone(), close))
            .child(address)
            .child(row().child(star))
            .children(self.store_links(first, cx));
        for view in place {
            body = body
                .child(divider(cx))
                .children(self.store_event_block(view, cx));
        }
        body
    }

    /// The distance from home and the store's website, when there is either.
    fn store_links(&self, first: &StoreEventView, cx: &Context<Self>) -> Option<Div> {
        let store = &first.event;
        let distance = words().distance(first.distance_km).map(|km| {
            let name = format!("store-{}-distance", store.store_id);
            hinted(name.clone(), badge(km, cx), t("badge.distance")).located(name)
        });
        let link = store.store_link.clone();
        let website = (!link.is_empty()).then(|| {
            Button::new(
                format!("store-{}-website", store.store_id),
                t("card.website"),
            )
            .quiet()
            .icon(Icon::Link)
            .on_click(cx.listener(move |tab, _, _, cx| tab.open(&link, cx)))
        });
        if distance.is_none() && website.is_none() {
            return None;
        }
        Some(
            row()
                .flex_wrap()
                .gap(px(6.0))
                .children(distance)
                .children(website),
        )
    }

    /// One event of the store.
    fn store_event_block(&self, view: &StoreEventView, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (event, now) = (&view.event, self.services.clock.now());
        let palette = theme::active(cx);
        let mut block = vec![
            div()
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(event_day(event))
                .into_any_element(),
            div()
                .text_size(px(TEXT))
                .text_color(palette.fg_dim)
                .child(event.series.clone())
                .into_any_element(),
        ];
        block.extend(self.event_badges(view, cx));
        block.extend(
            self.entries
                .update(cx, |entries, cx| entries.row(view, now, cx)),
        );
        block.push(self.event_buttons(view, cx));
        let habits = self
            .entries
            .update(cx, |entries, cx| entries.habits(view, cx));
        block.extend(
            self.details
                .update(cx, |details, cx| details.panel(view, habits, cx)),
        );
        block
    }

    /// The event's countdown, fee, places or players in, and whether it was cancelled, in a row; `None` without any.
    fn event_badges(&self, view: &StoreEventView, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (event, id) = (&view.event, view.event.id);
        let today = local_date(self.services.clock.now());
        let countdown = words().countdown(Some(view.days_until(today))).map(|text| {
            badge(text, cx)
                .located(format!("event-{id}-countdown"))
                .into_any_element()
        });
        let mut badges: Vec<AnyElement> = countdown.into_iter().collect();
        badges.extend(store_badges(&self.details, event, cx));
        if event.cancelled {
            let cancelled = role_badge(t("badge.cancelled"), Role::Removed, cx);
            badges.push(
                cancelled
                    .located(format!("event-{id}-cancelled"))
                    .into_any_element(),
            );
        }
        (!badges.is_empty()).then(|| {
            row()
                .flex_wrap()
                .gap(px(6.0))
                .children(badges)
                .into_any_element()
        })
    }

    /// "Open in TCG+" and Details.
    fn event_buttons(&self, view: &StoreEventView, cx: &mut Context<Self>) -> AnyElement {
        let (id, link) = (view.event.id, view.event.link());
        let open = Button::new(format!("event-{id}-open"), t("card.open_in_tcg_plus"))
            .icon(Icon::OpenInNew)
            .tooltip(t("card.tcg_plus_tip"))
            .on_click(cx.listener(move |tab, _, _, cx| tab.open(&link, cx)));
        let details = self
            .details
            .update(cx, |details, cx| details.button(view, cx));
        row()
            .flex_wrap()
            .gap(px(2.0))
            .child(open)
            .child(details)
            .into_any_element()
    }
}
