/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.387335
+ Revised: 	2026/12/21 10:12:10.819937
*/

//! Buttons: with words, with an icon alone, a link, and a whole tile or card that is one.

use super::{Availability, Click, Emphasis, Look, Pressable, look, spinner, tip};
use crate::{
    Located,
    icons::{Icon, small_icon},
    style::{CONTROL, ICON, ROUND, TEXT, row},
    theme,
};
use gpui::{
    AnyElement, App, ClickEvent, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use std::rc::Rc;

/// A button that says what it does.
#[derive(IntoElement)]
pub struct Button {
    id: SharedString,
    label: SharedString,
    icon: Option<Icon>,
    emphasis: Emphasis,
    availability: Availability,
    busy: bool,
    tooltip: Option<SharedString>,
    on_click: Option<Click>,
}

impl Button {
    /// An outlined button; `primary`, `quiet`, `accent` and `danger` make it another kind.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            emphasis: Emphasis::Secondary,
            availability: Availability::Enabled,
            busy: false,
            tooltip: None,
            on_click: None,
        }
    }

    #[must_use]
    pub fn emphasis(mut self, emphasis: Emphasis) -> Self {
        self.emphasis = emphasis;
        self
    }

    #[must_use]
    pub fn primary(self) -> Self {
        self.emphasis(Emphasis::Primary)
    }

    #[must_use]
    pub fn quiet(self) -> Self {
        self.emphasis(Emphasis::Quiet)
    }

    #[must_use]
    pub fn accent(self) -> Self {
        self.emphasis(Emphasis::Accent)
    }

    #[must_use]
    pub fn danger(self) -> Self {
        self.emphasis(Emphasis::Danger)
    }

    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether it works; a condition reads as it: `.enabled(!checking)`.
    #[must_use]
    pub fn enabled(mut self, availability: impl Into<Availability>) -> Self {
        self.availability = availability.into();
        self
    }

    /// What it started is under way: dimmed, with a spinner for its icon.
    #[must_use]
    pub fn busy(mut self, under_way: impl Into<Availability>) -> Self {
        self.busy = under_way.into().is_enabled();
        if self.busy {
            self.availability = Availability::Disabled;
        }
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

    fn mark(&self, colors: &Look, cx: &App) -> Option<AnyElement> {
        if self.busy {
            return Some(spinner(ICON, colors.icon, cx).into_any_element());
        }
        let icon = self.icon?;
        Some(small_icon(icon, colors.icon).into_any_element())
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        crate::located::note_label(&self.id, &self.label, cx);
        let colors = look(self.emphasis, self.availability, theme::active(cx));
        let mark = self.mark(&colors, cx);
        let has_mark = mark.is_some();
        let pressable = Pressable::new(&self.id, self.availability).on_click(self.on_click);
        dressed(pressable.element(window, cx), &colors)
            .h(px(CONTROL))
            .gap(px(6.0))
            .px(px(14.0))
            .when(has_mark, |button| button.pl(px(10.0)))
            .text_size(px(TEXT))
            .font_weight(FontWeight::MEDIUM)
            .children(mark)
            .child(self.label)
            .when_some(self.tooltip, |button, text| button.tooltip(tip(text)))
            .located(self.id)
    }
}

/// `button` in the colours of `look`, its content in a row.
fn dressed(button: Stateful<Div>, look: &Look) -> Stateful<Div> {
    let hover = look.hover;
    button
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .text_color(look.text)
        .border_1()
        .border_color(look.edge.unwrap_or(gpui::transparent_black()))
        .when_some(look.fill, Styled::bg)
        .hover(move |style| style.bg(hover))
}

/// A button that is only an icon; its tooltip says what it does, so it always has one.
#[derive(IntoElement)]
pub struct IconButton {
    id: SharedString,
    icon: Icon,
    tooltip: SharedString,
    emphasis: Emphasis,
    availability: Availability,
    over_picture: bool,
    on_click: Option<Click>,
}

impl IconButton {
    pub fn new(id: impl Into<SharedString>, icon: Icon, tooltip: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            tooltip: tooltip.into(),
            emphasis: Emphasis::Quiet,
            availability: Availability::Enabled,
            over_picture: false,
            on_click: None,
        }
    }

    #[must_use]
    pub fn emphasis(mut self, emphasis: Emphasis) -> Self {
        self.emphasis = emphasis;
        self
    }

    #[must_use]
    pub fn enabled(mut self, availability: impl Into<Availability>) -> Self {
        self.availability = availability.into();
        self
    }

    /// On a see-through round of the surface's colour, so it shows on light and dark pictures alike.
    #[must_use]
    pub fn over_picture(mut self) -> Self {
        self.over_picture = true;
        self
    }

    #[must_use]
    pub fn on_click(mut self, act: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(act));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        let mut colors = look(self.emphasis, self.availability, palette);
        if self.emphasis == Emphasis::Quiet && self.availability.is_enabled() {
            // A lone icon is the whole button: in the text's colour, as a row of them would shout in the accent.
            colors.icon = palette.fg.into();
        }
        if self.over_picture {
            colors.fill = Some(gpui::Hsla::from(palette.bg).opacity(0.7));
            colors.hover = palette.surface_high.into();
        }
        let pressable = Pressable::new(&self.id, self.availability)
            .round(CONTROL / 2.0)
            .on_click(self.on_click);
        dressed(pressable.element(window, cx), &colors)
            .size(px(CONTROL))
            .child(small_icon(self.icon, colors.icon))
            .tooltip(tip(self.tooltip))
            .located(self.id)
    }
}

/// Words that open something: a web page, another tab.
#[derive(IntoElement)]
pub struct Link {
    id: SharedString,
    text: SharedString,
    tooltip: Option<SharedString>,
    on_click: Option<Click>,
}

impl Link {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            tooltip: None,
            on_click: None,
        }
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

impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = theme::active(cx).link();
        Pressable::new(&self.id, Availability::Enabled)
            .round(2.0)
            .on_click(self.on_click)
            .element(window, cx)
            .min_w_0()
            .text_color(color)
            .hover(Styled::underline)
            .child(self.text)
            .when_some(self.tooltip, |link, text| link.tooltip(tip(text)))
            .located(self.id)
    }
}

/// A box that is a button as a whole: a product's tile, a theme's swatch, a card's header.
#[derive(IntoElement)]
pub struct Tile {
    id: SharedString,
    content: AnyElement,
    tooltip: Option<SharedString>,
    selected: bool,
    plain: bool,
    on_click: Option<Click>,
}

impl Tile {
    pub fn new(id: impl Into<SharedString>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            tooltip: None,
            selected: false,
            plain: false,
            on_click: None,
        }
    }

    /// Drawn as the picked one of its kind.
    #[must_use]
    pub fn selected(mut self, selected: impl Into<Availability>) -> Self {
        self.selected = selected.into().is_enabled();
        self
    }

    /// No fill and no edge: only its content, which shades under the pointer.
    #[must_use]
    pub fn plain(mut self) -> Self {
        self.plain = true;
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

impl RenderOnce for Tile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        let hover = look(Emphasis::Quiet, Availability::Enabled, palette).hover;
        let edge = if self.selected {
            palette.primary
        } else {
            palette.outline
        };
        Pressable::new(&self.id, Availability::Enabled)
            .round(ROUND)
            .on_click(self.on_click)
            .element(window, cx)
            .min_w_0()
            .when(!self.plain, |tile| {
                tile.bg(palette.surface).border_1().border_color(edge)
            })
            .when(self.selected, |tile| tile.bg(palette.primary_soft()))
            // Over the content, which may have a fill of its own.
            .child(self.content)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(ROUND))
                    .hover(move |style| style.bg(hover)),
            )
            .when_some(self.tooltip, |tile, text| tile.tooltip(tip(text)))
            .located(self.id)
    }
}

/// Buttons side by side, going to another line where there is no room.
pub fn actions(buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    row().flex_wrap().gap_2().children(buttons)
}
