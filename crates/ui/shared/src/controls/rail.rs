/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:00:14.069518
+ Revised: 	2026/12/21 12:30:08.839631
*/

//! The places of the window, one under the other at its side: an icon with its name under it.

use super::{Availability, Click, Emphasis, Pressable, look};
use crate::{
    Located,
    icons::{Icon, icon},
    style::{TINY, column},
    theme::{self, Palette},
};
use gpui::{
    App, ClickEvent, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};
use std::rc::Rc;

/// The icon, and the rounded mark behind the one that is open.
const ICON: f32 = 22.0;
const MARK_WIDTH: f32 = 54.0;
const MARK_HEIGHT: f32 = 28.0;
/// The most a badge counts to.
const COUNTED: i64 = 99;

/// One place to go; the one that is open is marked.
#[derive(IntoElement)]
pub struct RailItem {
    id: SharedString,
    icon: Icon,
    label: SharedString,
    selected: bool,
    count: i64,
    on_click: Option<Click>,
}

impl RailItem {
    pub fn new(id: impl Into<SharedString>, icon: Icon, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            selected: false,
            count: 0,
            on_click: None,
        }
    }

    #[must_use]
    pub fn selected(mut self, selected: impl Into<Availability>) -> Self {
        self.selected = selected.into().is_enabled();
        self
    }

    /// How many things wait there, on a badge; none for zero.
    #[must_use]
    pub fn count(mut self, count: i64) -> Self {
        self.count = count;
        self
    }

    #[must_use]
    pub fn on_click(mut self, act: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(act));
        self
    }

    fn badge(&self, palette: &Palette) -> Option<impl IntoElement + use<>> {
        let text = match self.count {
            ..=0 => return None,
            1..=COUNTED => self.count.to_string(),
            _ => format!("{COUNTED}+"),
        };
        let badge = div()
            .absolute()
            .top(px(-2.0))
            .left(px(MARK_WIDTH / 2.0 + 3.0))
            .min_w(px(16.0))
            .h(px(16.0))
            .px(px(4.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .bg(palette.red)
            .text_color(palette.on(palette.red))
            .text_size(px(10.0))
            .line_height(px(16.0))
            .font_weight(FontWeight::BOLD)
            .whitespace_nowrap()
            .child(text);
        Some(badge.located(super::part(&self.id, "badge")))
    }

    fn mark(&self, palette: &Palette) -> Div {
        let color = if self.selected {
            palette.primary
        } else {
            palette.fg_dim
        };
        div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .w(px(MARK_WIDTH))
            .h(px(MARK_HEIGHT))
            .rounded(px(MARK_HEIGHT / 2.0))
            .when(self.selected, |mark| mark.bg(palette.primary_soft()))
            .child(icon(self.icon, ICON, color))
            .children(self.badge(palette))
    }
}

impl RenderOnce for RailItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        let hover = look(Emphasis::Quiet, Availability::Enabled, palette).hover;
        let mark = self.mark(palette);
        if self.selected {
            crate::located::note_selected(&self.id, cx);
        }
        let text = if self.selected {
            palette.fg
        } else {
            palette.fg_dim
        };
        let weight = if self.selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        };
        let label = div()
            .w_full()
            .text_center()
            .text_size(px(TINY))
            .line_height(px(TINY * 1.2))
            .text_color(text)
            .font_weight(weight)
            .child(self.label);
        Pressable::new(&self.id, Availability::Enabled)
            .on_click(self.on_click)
            .element(window, cx)
            .w_full()
            .py(px(4.0))
            .hover(move |style| style.bg(hover))
            .child(
                column()
                    .w_full()
                    .items_center()
                    .gap(px(2.0))
                    .child(mark)
                    .child(label),
            )
            .located(self.id)
    }
}
