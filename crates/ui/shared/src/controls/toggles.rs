/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:11.566824
+ Revised: 	2026/12/20 02:48:11.566824
*/

//! A checkbox and a switch: the whole row, its words included, is the control.

use super::{Availability, Picked, Pressable, tip};
use crate::{
    Located,
    icons::{Icon, icon},
    style::{DIMMED, DIMMED_FILL, ROUND_SMALL, row},
    theme::{self, Palette, mix},
};
use bounty_board_core::option_filter::Ticked;
use gpui::{
    App, Div, Hsla, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use std::rc::Rc;

/// A box to tick, followed by what it is about.
#[derive(IntoElement)]
pub struct Checkbox {
    id: SharedString,
    label: SharedString,
    ticked: Ticked,
    availability: Availability,
    on_change: Option<Picked<bool>>,
}

/// The box as Material draws it: ticked in the accent, its outline dim.
pub(super) fn tick_box(ticked: Ticked, availability: Availability, palette: &Palette) -> Div {
    let (glyph, color) = match ticked {
        Ticked::Yes => (Icon::CheckBox, palette.primary),
        Ticked::Partly => (Icon::IndeterminateCheckBox, palette.primary),
        Ticked::No => (Icon::CheckBoxOutlineBlank, palette.fg_dim),
    };
    let color = match availability {
        Availability::Enabled => color.into(),
        Availability::Disabled => Hsla::from(palette.fg).opacity(DIMMED),
    };
    icon(glyph, 20.0, color)
}

impl Checkbox {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        ticked: impl Into<Availability>,
    ) -> Self {
        let ticked = if ticked.into().is_enabled() {
            Ticked::Yes
        } else {
            Ticked::No
        };
        Self {
            id: id.into(),
            label: label.into(),
            ticked,
            availability: Availability::Enabled,
            on_change: None,
        }
    }

    #[must_use]
    pub fn ticked(mut self, ticked: Ticked) -> Self {
        self.ticked = ticked;
        self
    }

    #[must_use]
    pub fn enabled(mut self, availability: impl Into<Availability>) -> Self {
        self.availability = availability.into();
        self
    }

    /// Given whether it is to be ticked; the view then draws it so, or not.
    #[must_use]
    pub fn on_change(mut self, act: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(act));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        let asked = self.ticked != Ticked::Yes;
        toggle_row(
            &self.id,
            self.availability,
            asks(self.on_change, asked),
            window,
            cx,
        )
        .child(tick_box(self.ticked, self.availability, palette))
        .child(div().min_w_0().child(self.label))
        .located(self.id)
    }
}

/// A click that asks for `asked`.
fn asks<E: 'static>(on_change: Option<Picked<E>>, asked: E) -> Option<super::Click> {
    let on_change = on_change?;
    Some(Rc::new(move |_, window, cx| on_change(&asked, window, cx)))
}

#[expect(
    clippy::too_many_arguments,
    reason = "the window and the app are gpui's own pair"
)]
fn toggle_row(
    id: &SharedString,
    availability: Availability,
    on_click: Option<super::Click>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<Div> {
    let palette = theme::active(cx);
    let dimmed = Hsla::from(palette.fg).opacity(DIMMED);
    Pressable::new(id, availability)
        .round(ROUND_SMALL)
        .on_click(on_click)
        .element(window, cx)
        .flex()
        .items_center()
        .gap_2()
        .py(px(3.0))
        .pr_1()
        .when(!availability.is_enabled(), |row| row.text_color(dimmed))
}

/// On or off, acting at once.
#[derive(IntoElement)]
pub struct Switch {
    id: SharedString,
    label: SharedString,
    on: bool,
    availability: Availability,
    tooltip: Option<SharedString>,
    on_change: Option<Picked<bool>>,
}

const TRACK: (f32, f32) = (38.0, 22.0);
const KNOB: f32 = 14.0;

impl Switch {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        on: impl Into<Availability>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            on: on.into().is_enabled(),
            availability: Availability::Enabled,
            tooltip: None,
            on_change: None,
        }
    }

    #[must_use]
    pub fn enabled(mut self, availability: impl Into<Availability>) -> Self {
        self.availability = availability.into();
        self
    }

    #[must_use]
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Given whether it is to be on. The view saves it and draws what is saved, so a refused save puts it back.
    #[must_use]
    pub fn on_change(mut self, act: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(act));
        self
    }

    /// The track's fill and edge, and the knob.
    fn colors(&self, palette: &Palette) -> (Hsla, Hsla, Hsla) {
        let fg = Hsla::from(palette.fg);
        match (self.availability, self.on) {
            (Availability::Enabled, true) => {
                let fill = palette.primary;
                (fill.into(), fill.into(), palette.on(fill).into())
            }
            (Availability::Enabled, false) => {
                let edge = mix(palette.fg_dim, palette.surface_high, 0.7);
                (
                    palette.surface_high.into(),
                    edge.into(),
                    palette.fg_dim.into(),
                )
            }
            (Availability::Disabled, _) => {
                let faint = fg.opacity(DIMMED_FILL);
                (faint, faint, fg.opacity(DIMMED))
            }
        }
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (fill, edge, knob) = self.colors(theme::active(cx));
        let track = row()
            .flex_none()
            .w(px(TRACK.0))
            .h(px(TRACK.1))
            .px(px(3.0))
            .rounded(px(TRACK.1 / 2.0))
            .border_1()
            .border_color(edge)
            .bg(fill)
            .when(self.on, Styled::justify_end)
            .child(div().size(px(KNOB)).rounded(px(KNOB / 2.0)).bg(knob));
        toggle_row(
            &self.id,
            self.availability,
            asks(self.on_change, !self.on),
            window,
            cx,
        )
        .child(track)
        .child(div().min_w_0().child(self.label))
        .when_some(self.tooltip, |switch, text| switch.tooltip(tip(text)))
        .located(self.id)
    }
}
