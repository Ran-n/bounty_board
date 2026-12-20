/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:11.302916
+ Revised: 	2026/12/20 02:48:11.302916
*/

//! One of a few choices, all in sight, side by side.

use super::{Availability, Picked, Pressable, dropdown::Choice, part};
use crate::{
    Located,
    style::{CONTROL, DIMMED, ROUND, SMALL, row},
    theme,
};
use gpui::{
    App, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, prelude::FluentBuilder, px,
};
use std::rc::Rc;

#[derive(IntoElement)]
pub struct Segmented {
    id: SharedString,
    choices: Vec<Choice>,
    picked: SharedString,
    availability: Availability,
    on_pick: Option<Picked<str>>,
}

impl Segmented {
    /// `picked` is the key of the choice in force; each is called `<id>-<key>`.
    pub fn new(
        id: impl Into<SharedString>,
        choices: Vec<Choice>,
        picked: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            choices,
            picked: picked.into(),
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
    pub fn on_pick(mut self, act: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(act));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        let enabled = self.availability.is_enabled();
        let segments = self.choices.iter();
        let segments: Vec<_> = segments
            .map(|choice| self.segment(choice, window, cx).into_any_element())
            .collect();
        row()
            .flex_none()
            .h(px(CONTROL))
            .p(px(3.0))
            .gap(px(2.0))
            .rounded(px(ROUND))
            .border_1()
            .border_color(palette.outline)
            .bg(palette.surface)
            .text_size(px(SMALL))
            .whitespace_nowrap()
            .when(!enabled, |bar| {
                bar.text_color(Hsla::from(palette.fg).opacity(DIMMED))
            })
            .children(segments)
            .located(self.id)
    }
}

impl Segmented {
    fn segment(
        &self,
        choice: &Choice,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let palette = theme::active(cx);
        let on = choice.key == self.picked;
        let (act, key) = (self.on_pick.clone(), choice.key.clone());
        let name = part(&self.id, &key);
        let click: super::Click = Rc::new(move |_, window, cx| {
            if let Some(act) = &act {
                act(&key, window, cx);
            }
        });
        Pressable::new(&name, self.availability)
            .round(ROUND - 3.0)
            .on_click(Some(click))
            .element(window, cx)
            .flex()
            .items_center()
            .h_full()
            .px(px(12.0))
            .when(on, |segment| segment.bg(palette.primary_soft()))
            .when(!on && self.availability.is_enabled(), |segment| {
                segment.hover(|style| style.bg(palette.surface_high))
            })
            .child(choice.text.clone())
            .located(name)
    }
}
