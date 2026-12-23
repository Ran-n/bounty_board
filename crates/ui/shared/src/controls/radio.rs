/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:15.967119
+ Revised: 	2026/12/20 15:29:15.967119
*/

//! One of several answers: a round mark beside each, of which one at most is picked. The whole row is the control.

use super::{Availability, Click, Pressable};
use crate::{
    Located,
    style::{DIMMED, ROUND_SMALL},
    theme,
};
use gpui::{
    App, ClickEvent, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    div, prelude::FluentBuilder, px,
};
use std::rc::Rc;

/// The ring, and the dot in it.
const RING: f32 = 16.0;
const DOT: f32 = 8.0;

/// One answer of a set; the view draws the others beside it and keeps which is picked.
#[derive(IntoElement)]
pub struct Radio {
    id: SharedString,
    label: SharedString,
    picked: bool,
    availability: Availability,
    on_pick: Option<Click>,
}

impl Radio {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        picked: impl Into<Availability>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            picked: picked.into().is_enabled(),
            availability: Availability::Enabled,
            on_pick: None,
        }
    }

    #[must_use]
    pub fn enabled(mut self, availability: impl Into<Availability>) -> Self {
        self.availability = availability.into();
        self
    }

    #[must_use]
    pub fn on_pick(mut self, act: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(act));
        self
    }
}

impl RenderOnce for Radio {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        let dimmed = Hsla::from(palette.fg).opacity(DIMMED);
        let enabled = self.availability.is_enabled();
        let color = match (enabled, self.picked) {
            (false, _) => dimmed,
            (true, true) => palette.primary.into(),
            (true, false) => palette.fg_dim.into(),
        };
        let dot = self
            .picked
            .then(|| div().size(px(DOT)).rounded(px(DOT / 2.0)).bg(color));
        let mark = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(RING))
            .rounded(px(RING / 2.0))
            .border_2()
            .border_color(color)
            .children(dot);
        Pressable::new(&self.id, self.availability)
            .round(ROUND_SMALL)
            .on_click(self.on_pick)
            .element(window, cx)
            .flex()
            .items_center()
            .gap_2()
            .py(px(4.0))
            .pl(px(2.0))
            .pr_1()
            .when(!enabled, |row| row.text_color(dimmed))
            .child(mark)
            .child(div().min_w_0().child(self.label))
            .located(self.id)
    }
}
