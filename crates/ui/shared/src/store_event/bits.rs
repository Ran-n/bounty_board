/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:17.032959
+ Revised: 	2026/12/20 15:29:17.032959
*/

//! Small parts of a store event's card.

use super::EventDetails;
use crate::{
    cards::badges,
    controls::{Availability, Button},
    icons::Icon,
};
use bounty_board_i18n::t;
use bounty_board_stores::{StoreEvent, page_words};
use gpui::{AnyElement, App, ClickEvent, Entity, SharedString, Window};

/// The entry fee, players in (or places) and lottery badges of one store event, called `event-<id>-badge-0`….
pub fn store_badges(
    details: &Entity<EventDetails>,
    event: &StoreEvent,
    cx: &App,
) -> Vec<AnyElement> {
    let details = details.read(cx);
    let page = details.count(event.id);
    let shown = page_words().card_badges(event, page.as_ref(), details.problem(event.id));
    badges(&format!("event-{}-badge", event.id), &shown, cx)
}

/// Labelled toggle that says it is about the store, not one of its events.
pub fn favourite_store_button(
    id: impl Into<SharedString>,
    favourite: impl Into<Availability>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let button = if favourite.into().is_enabled() {
        Button::new(id, t("stores.favourite"))
            .primary()
            .icon(Icon::Star)
            .tooltip(t("stores.favourite_tip"))
    } else {
        Button::new(id, t("stores.add_favourite"))
            .icon(Icon::StarBorder)
            .tooltip(t("stores.add_favourite_tip"))
    };
    button.on_click(on_click)
}
