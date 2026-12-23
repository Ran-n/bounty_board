/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.471877
+ Revised: 	2026/12/21 09:00:30.407879
*/

//! Chips: one that is on or off, and the row of them that filters a list.

use super::{Availability, Click, Picked, Pressable, part, tip};
use crate::{
    Located,
    icons::{Icon, icon},
    style::{DIMMED, SMALL, row},
    theme,
};
use bounty_board_core::option_filter::{OptionFilter, Toggle};
use bounty_board_i18n::t;
use gpui::{
    App, ClickEvent, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, prelude::FluentBuilder, px,
};
use std::rc::Rc;

pub(super) const HEIGHT: f32 = 30.0;

/// A short word that is picked or not.
#[derive(IntoElement)]
pub struct Chip {
    id: SharedString,
    label: SharedString,
    picked: bool,
    availability: Availability,
    tooltip: Option<SharedString>,
    on_click: Option<Click>,
}

impl Chip {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            picked: false,
            availability: Availability::Enabled,
            tooltip: None,
            on_click: None,
        }
    }

    /// The hint under the pointer: what a chip whose words are short stands for.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    #[must_use]
    pub fn picked(mut self, picked: impl Into<Availability>) -> Self {
        self.picked = picked.into().is_enabled();
        self
    }

    #[must_use]
    pub fn enabled(mut self, availability: impl Into<Availability>) -> Self {
        self.availability = availability.into();
        self
    }

    #[must_use]
    pub fn on_click(mut self, act: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(act));
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        let fill = if self.picked {
            palette.primary_soft()
        } else {
            palette.surface
        };
        let hover = if self.picked {
            fill
        } else {
            palette.surface_high
        };
        let enabled = self.availability.is_enabled();
        let (ink, mark) = if enabled {
            (Hsla::from(palette.fg), Hsla::from(palette.primary))
        } else {
            let dimmed = Hsla::from(palette.fg).opacity(DIMMED);
            (dimmed, dimmed)
        };
        Pressable::new(&self.id, self.availability)
            .on_click(self.on_click)
            .element(window, cx)
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .h(px(HEIGHT))
            .px(px(10.0))
            .when(self.picked, |chip| chip.pl(px(7.0)))
            .bg(fill)
            .border_1()
            .border_color(palette.outline)
            .text_color(ink)
            .text_size(px(SMALL))
            .whitespace_nowrap()
            .when(enabled, |chip| chip.hover(move |style| style.bg(hover)))
            .children(self.picked.then(|| icon(Icon::Check, 15.0, mark)))
            .child(self.label)
            .when_some(self.tooltip, |chip, text| chip.tooltip(tip(text)))
            .located(self.id)
    }
}

/// "All" and a chip per option of an [`OptionFilter`].
#[derive(IntoElement)]
pub struct ChipFilter {
    id: SharedString,
    /// Each toggle: its key, its words and whether it is on.
    chips: Vec<(String, SharedString, bool)>,
    on_toggle: Option<Picked<str>>,
}

impl ChipFilter {
    /// `label` names an option on screen. Each chip is called `<id>-<option>`, "All" `<id>-*`.
    pub fn new(
        id: impl Into<SharedString>,
        filter: &OptionFilter,
        label: impl Fn(&str) -> String,
    ) -> Self {
        let all = (Toggle::All, t("filter.all"));
        let options = filter.options().iter();
        let options = options.map(|option| (Toggle::Option(option), label(option)));
        let chips = std::iter::once(all).chain(options);
        Self {
            id: id.into(),
            chips: chips
                .map(|(toggle, text)| (toggle.key().to_owned(), text.into(), filter.is_on(toggle)))
                .collect(),
            on_toggle: None,
        }
    }

    /// Given the toggle's key, for [`Toggle::of`].
    #[must_use]
    pub fn on_toggle(mut self, act: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(act));
        self
    }
}

impl RenderOnce for ChipFilter {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            id,
            chips,
            on_toggle,
        } = self;
        let name = id.clone();
        let chips = chips.into_iter().map(move |(key, text, on)| {
            let act = on_toggle.clone();
            Chip::new(part(&id, &key), text)
                .picked(on)
                .on_click(move |_, window, cx| {
                    if let Some(act) = &act {
                        act(&key, window, cx);
                    }
                })
        });
        row().flex_wrap().gap(px(6.0)).children(chips).located(name)
    }
}
