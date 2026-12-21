/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:16.379440
+ Revised: 	2026/12/20 15:45:22.703923
*/

//! A chip that acts and says how something stands: a player's entry in a store event, a detail to copy, who is going.

use super::{Availability, Click, Pressable, spinner, tip};
use crate::{
    Located,
    icons::{Icon, icon},
    style::{DIMMED, SMALL, TEXT},
    theme::{self, Palette, Role, mix},
};
use gpui::{
    App, ClickEvent, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, prelude::FluentBuilder, px,
};
use std::rc::Rc;

const HEIGHT: f32 = 30.0;
const ICON: f32 = 16.0;

/// How a [`StatusChip`] stands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipTone {
    /// Something to do: an outline in the accent colour.
    Offer,
    /// Done: the green status.
    Done,
    /// Set to happen: filled with the accent colour.
    Set,
    /// Something small to do with a value: a quiet outline.
    Quiet,
    /// As the picked one of its kind.
    Picked,
}

/// The colours of a chip.
struct Dress {
    fill: Option<Hsla>,
    edge: Hsla,
    text: Hsla,
    icon: Hsla,
    hover: Hsla,
}

impl ChipTone {
    fn dress(self, palette: &Palette) -> Dress {
        let (fg, primary) = (Hsla::from(palette.fg), Hsla::from(palette.primary));
        let offer = Dress {
            fill: None,
            edge: primary,
            text: fg,
            icon: primary,
            hover: primary.opacity(0.12),
        };
        let solid = |fill: theme::Color, ink: theme::Color| Dress {
            fill: Some(fill.into()),
            edge: gpui::transparent_black(),
            text: ink.into(),
            icon: ink.into(),
            hover: mix(fill, palette.fg, 0.88).into(),
        };
        match self {
            Self::Offer => offer,
            Self::Done => solid(palette.tint(Role::New), palette.ink(Role::New)),
            Self::Set => solid(palette.primary, palette.on(palette.primary)),
            Self::Quiet => Dress {
                edge: mix(palette.fg, palette.outline, 0.12).into(),
                hover: fg.opacity(0.08),
                ..offer
            },
            Self::Picked => Dress {
                edge: palette.outline.into(),
                icon: primary,
                ..solid(palette.primary_soft(), palette.fg)
            },
        }
    }
}

/// An icon and a few words, pressed as a whole.
#[derive(IntoElement)]
pub struct StatusChip {
    id: SharedString,
    icon: Icon,
    text: SharedString,
    tone: ChipTone,
    busy: bool,
    tooltip: Option<SharedString>,
    on_click: Option<Click>,
}

impl StatusChip {
    pub fn new(
        id: impl Into<SharedString>,
        (icon, text): (Icon, impl Into<SharedString>),
        tone: ChipTone,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            text: text.into(),
            tone,
            busy: false,
            tooltip: None,
            on_click: None,
        }
    }

    /// What it started is under way: dimmed, with a spinner for its icon, and it takes no click.
    #[must_use]
    pub fn busy(mut self, under_way: impl Into<Availability>) -> Self {
        self.busy = under_way.into().is_enabled();
        self
    }

    #[must_use]
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    #[must_use]
    pub fn on_click(mut self, act: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(act));
        self
    }
}

impl RenderOnce for StatusChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut dress = self.tone.dress(theme::active(cx));
        if self.busy {
            for color in [&mut dress.text, &mut dress.icon, &mut dress.edge] {
                *color = color.opacity(color.a * (DIMMED + 0.2));
            }
        }
        let mark = if self.busy {
            spinner(ICON, dress.icon, cx)
        } else {
            icon(self.icon, ICON, dress.icon).into_any_element()
        };
        let small = matches!(self.tone, ChipTone::Quiet | ChipTone::Picked);
        let hover = dress.hover;
        Pressable::new(&self.id, Availability::from(!self.busy))
            .on_click(self.on_click)
            .element(window, cx)
            .flex()
            .flex_none()
            .max_w_full()
            .items_center()
            .gap(px(6.0))
            .h(px(HEIGHT))
            .pl(px(8.0))
            .pr(px(10.0))
            .border_1()
            .border_color(dress.edge)
            .when_some(dress.fill, Styled::bg)
            .text_color(dress.text)
            .text_size(px(if small { SMALL } else { TEXT }))
            .when(!small, |chip| chip.font_weight(FontWeight::SEMIBOLD))
            .whitespace_nowrap()
            .when(!self.busy, |chip| chip.hover(move |style| style.bg(hover)))
            .child(mark)
            .child(gpui::div().min_w_0().truncate().child(self.text))
            .when_some(self.tooltip, |chip, text| chip.tooltip(tip(text)))
            .located(self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::ChipTone;
    use crate::theme::{
        Role,
        catalogue::{GRUVBOX_DARK, GRUVBOX_LIGHT},
    };
    use gpui::Hsla;

    #[test]
    fn unit_each_tone_has_the_colours_of_what_it_says() {
        for palette in [&GRUVBOX_DARK, &GRUVBOX_LIGHT] {
            let offer = ChipTone::Offer.dress(palette);
            assert_eq!((offer.fill, offer.edge), (None, palette.primary.into()));
            let done = ChipTone::Done.dress(palette);
            assert_eq!(done.fill, Some(palette.tint(Role::New).into()));
            assert_eq!(done.text, Hsla::from(palette.ink(Role::New)));
            let set = ChipTone::Set.dress(palette);
            assert_eq!(set.fill, Some(palette.primary.into()));
            assert_eq!(set.text, Hsla::from(palette.on(palette.primary)));
            assert_eq!(ChipTone::Quiet.dress(palette).fill, None);
            assert!(ChipTone::Picked.dress(palette).fill.is_some());
        }
    }
}
