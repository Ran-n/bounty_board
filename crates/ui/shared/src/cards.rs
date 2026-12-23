/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:15.709091
+ Revised: 	2026/12/20 15:45:23.063421
*/

//! The frame of the cards that list tournaments and store events: a date on the left, what it is about on the right.

use crate::{
    controls::{badge, hinted, role_badge},
    style::{ROUND_CARD, SMALL, column},
    theme::{self, Role},
};
use bounty_board_stores::{Badge, Tone};
use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px,
};

const DATE_WIDTH: f32 = 56.0;
/// How much of a card that is over or gone still shows.
const FADED: f32 = 0.5;

/// One event in a list: its date block on the left, its details on the right.
pub fn event_card(date: Div, body: impl IntoElement, cx: &App) -> Div {
    let palette = theme::active(cx);
    div()
        .flex()
        .items_start()
        .w_full()
        .gap(px(14.0))
        .px(px(14.0))
        .py(px(12.0))
        .rounded(px(ROUND_CARD))
        .bg(palette.surface)
        .border_1()
        .border_color(palette.outline)
        .child(date)
        .child(div().flex_1().min_w_0().child(body))
}

/// The card of an event that is over, cancelled or gone.
#[must_use]
pub fn faded(card: Div) -> Div {
    card.opacity(FADED)
}

/// A big day number over a small line: the month, or the time of day.
pub fn date_block(day: impl Into<SharedString>, below: impl Into<SharedString>, cx: &App) -> Div {
    let palette = theme::active(cx);
    let day = div()
        .text_size(px(26.0))
        .line_height(px(32.0))
        .font_weight(FontWeight::BOLD)
        .child(day.into());
    let below = div()
        .text_size(px(SMALL))
        .line_height(px(SMALL * 1.35))
        .text_color(palette.fg_dim)
        .child(below.into());
    column()
        .flex_none()
        .w(px(DATE_WIDTH))
        .items_center()
        .border_r_1()
        .border_color(palette.outline)
        .child(day)
        .child(below)
}

/// The badges of one store event, each called `<id>-0`, `<id>-1`…
pub fn badges(id: &str, badges: &[Badge], cx: &App) -> Vec<AnyElement> {
    labelled((id, badges), |text| badge(text, cx), cx)
}

/// [`badges`] on a panel, whose own colour a neutral badge has: there it takes the card's, or it would be bare text.
pub(crate) fn badges_on_panel(id: &str, badges: &[Badge], cx: &App) -> Vec<AnyElement> {
    let neutral = |text| badge(text, cx).bg(theme::active(cx).surface);
    labelled((id, badges), neutral, cx)
}

fn labelled(
    (id, badges): (&str, &[Badge]),
    neutral: impl Fn(String) -> Div,
    cx: &App,
) -> Vec<AnyElement> {
    let drawn = |(at, shown): (usize, &Badge)| {
        let text = shown.text.clone();
        let label = match role(shown.tone) {
            Some(role) => role_badge(text, role, cx),
            None => neutral(text),
        };
        named_badge(&format!("{id}-{at}"), label, shown.hint.clone())
    };
    badges.iter().enumerate().map(drawn).collect()
}

/// A badge the UI tests find by `id`, with its hint when it has one.
pub(crate) fn named_badge(id: &str, label: Div, hint: Option<String>) -> AnyElement {
    use crate::Located;
    let id = SharedString::from(id.to_owned());
    match hint {
        Some(hint) => hinted(id.clone(), label, hint)
            .located(id)
            .into_any_element(),
        None => label.located(id).into_any_element(),
    }
}

fn role(tone: Tone) -> Option<Role> {
    match tone {
        Tone::Plain => None,
        Tone::New => Some(Role::New),
        Tone::Info => Some(Role::Info),
        Tone::Soon => Some(Role::Soon),
        Tone::Removed => Some(Role::Removed),
    }
}
