/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:39.053604
+ Revised: 	2026/12/20 15:29:39.053604
*/

//! The price, countdown and distance badges of a tournament, and the link to its page.

use crate::{
    cards::named_badge,
    controls::{Button, badge},
    icons::Icon,
    links,
};
use bounty_board_core::{
    money::TicketPrice,
    words::{price_label, words},
};
use bounty_board_i18n::{t, t_with};
use bounty_board_settings::Browsers;
use gpui::{AnyElement, App, SharedString};
use std::sync::Arc;

/// The price to enter, with where it came from under the pointer; `None` while none is known.
pub fn price_badge(id: &str, price: Option<&TicketPrice>, cx: &App) -> Option<AnyElement> {
    let label = price_label(price)?;
    let text = t_with("badge.entry", &[("price", &label)]);
    Some(named_badge(
        id,
        badge(text, cx),
        Some(words().price_note(price)),
    ))
}

/// TODAY, TOMORROW or in Nd, neutral; `None` when the tournament is past or undated.
pub fn countdown_badge(id: &str, days: Option<i64>, cx: &App) -> Option<AnyElement> {
    let text = words().countdown(days)?;
    Some(named_badge(id, badge(text, cx), None))
}

/// The distance from home; `None` when no home is set.
pub fn distance_badge(id: &str, km: Option<f64>, cx: &App) -> Option<AnyElement> {
    let text = words().distance(km)?;
    Some(named_badge(id, badge(text, cx), Some(t("badge.distance"))))
}

/// Opens the tournament's page on the official site.
pub fn event_page_button(
    id: impl Into<SharedString>,
    url: &str,
    browsers: &Arc<Browsers>,
) -> Button {
    let (url, browsers) = (url.to_owned(), Arc::clone(browsers));
    Button::new(id, t("card.event_page"))
        .quiet()
        .icon(Icon::Link)
        .on_click(move |_, _, cx| links::open(&browsers, &url, cx))
}
