/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:11.485270
+ Revised: 	2026/12/21 09:00:30.637269
*/

//! What content sits on: cards, panels, the sections of Settings, parts that open, and what stands in for a list
//! that is empty or not read yet.

use super::{Availability, Click, Pressable, look, spinner};
use crate::{
    Located,
    icons::{Icon, icon, small_icon},
    style::{ROUND, ROUND_CARD, SMALL, TEXT, column, note},
    theme,
};
use bounty_board_i18n::t;
use gpui::{
    AnyElement, App, ClickEvent, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, Styled, Window, div, px,
};
use std::rc::Rc;

/// A card: a step up from the page, its children in a column.
pub fn card(cx: &App) -> Div {
    let palette = theme::active(cx);
    column()
        .gap_2()
        .p(px(16.0))
        .rounded(px(ROUND_CARD))
        .bg(palette.surface)
        .border_1()
        .border_color(palette.outline)
}

/// A panel inside a card: another step up.
pub fn panel(cx: &App) -> Div {
    column()
        .gap(px(4.0))
        .p(px(10.0))
        .rounded(px(ROUND))
        .bg(theme::active(cx).surface_high)
}

pub fn section_title(text: &str, cx: &App) -> Div {
    div()
        .text_size(px(SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::active(cx).fg_dim)
        .child(text.to_uppercase())
}

/// A card of Settings: its title, a note under it when it has one, then what it holds.
pub fn section(title: &str, explained: Option<String>, cx: &App) -> Div {
    card(cx)
        .gap(px(10.0))
        .child(section_title(title, cx))
        .children(explained.map(|text| note(text, cx)))
}

/// What a list shows when there is nothing in it.
pub fn empty_state(text: impl Into<SharedString>, shown: Icon, cx: &App) -> Div {
    let dim = theme::active(cx).fg_dim;
    stand_in(icon(shown, 40.0, dim).into_any_element(), text.into(), cx)
}

/// What a view shows until its first data is read.
pub fn loading_state(cx: &App) -> Div {
    let dim = theme::active(cx).fg_dim;
    stand_in(spinner(40.0, dim, cx), t("common.loading").into(), cx)
}

/// In the middle of the room it is given: across, and down too where the room is as tall as its place.
fn stand_in(mark: AnyElement, text: SharedString, cx: &App) -> Div {
    column()
        .size_full()
        .flex_grow()
        .items_center()
        .justify_center()
        .gap_2()
        .p(px(40.0))
        .text_color(theme::active(cx).fg_dim)
        .child(mark)
        .child(text)
}

/// A part that opens under its title. Whether it is open is the view's, which remembers it.
#[derive(IntoElement)]
pub struct Expandable {
    id: SharedString,
    title: SharedString,
    open: bool,
    content: Vec<AnyElement>,
    on_toggle: Option<Click>,
}

impl Expandable {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        open: impl Into<Availability>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            open: open.into().is_enabled(),
            content: Vec::new(),
            on_toggle: None,
        }
    }

    #[must_use]
    pub fn on_toggle(mut self, act: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(act));
        self
    }
}

impl ParentElement for Expandable {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for Expandable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = look(
            super::Emphasis::Quiet,
            Availability::Enabled,
            theme::active(cx),
        );
        let arrow = if self.open {
            Icon::ExpandLess
        } else {
            Icon::ExpandMore
        };
        let title = Pressable::new(&self.id, Availability::Enabled)
            .on_click(self.on_toggle)
            .element(window, cx)
            .flex()
            .items_center()
            .gap(px(6.0))
            .px_2()
            .py(px(6.0))
            .text_size(px(TEXT))
            .font_weight(FontWeight::MEDIUM)
            .hover(move |style| style.bg(colors.hover))
            .child(small_icon(arrow, colors.icon))
            .child(div().min_w_0().child(self.title))
            .located(self.id);
        let content = self
            .open
            .then(|| column().gap_2().pt_1().children(self.content));
        column()
            .w_full()
            .child(div().flex().child(title))
            .children(content)
    }
}
