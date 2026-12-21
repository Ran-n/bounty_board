/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:12.576587
+ Revised: 	2026/12/21 12:30:08.763090
*/

//! A field as drawn: its label, the box with the line in it, and what is said under it.

use super::{element::LineElement, input::TextInput};
use crate::{
    Located,
    controls::{BoxLook, IconButton, Place, box_look, part},
    icons::{Icon, small_icon},
    style::{CONTROL, ROUND, SMALL, TEXT, column, row},
    theme::{self, Palette, Role},
};
use bounty_board_core::line_edit::Mask;
use bounty_board_i18n::t;
use gpui::{
    AnyElement, App, Div, Entity, FocusHandle, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};

#[derive(IntoElement)]
pub struct TextField {
    input: Entity<TextInput>,
    label: Option<SharedString>,
    hint: SharedString,
    icon: Option<Icon>,
    before: Option<AnyElement>,
    suffix: Option<SharedString>,
    after: Option<AnyElement>,
    help: Option<SharedString>,
    error: Option<SharedString>,
    clears: bool,
    width: Option<f32>,
}

impl TextField {
    /// The field of `input`, as wide as its place.
    pub fn new(input: &Entity<TextInput>) -> Self {
        Self {
            input: input.clone(),
            label: None,
            hint: SharedString::default(),
            icon: None,
            before: None,
            suffix: None,
            after: None,
            help: None,
            error: None,
            clears: false,
            width: None,
        }
    }

    #[must_use]
    pub fn label(mut self, text: impl Into<SharedString>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// Shown in the box while it is empty.
    #[must_use]
    pub fn hint(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Something in the box before the text, such as a country to pick.
    #[must_use]
    pub fn before(mut self, element: impl IntoElement) -> Self {
        self.before = Some(element.into_any_element());
        self
    }

    /// A unit after the text ("km").
    #[must_use]
    pub fn suffix(mut self, text: impl Into<SharedString>) -> Self {
        self.suffix = Some(text.into());
        self
    }

    /// Something in the box after the text and its unit, such as a button of its own.
    #[must_use]
    pub fn after(mut self, element: impl IntoElement) -> Self {
        self.after = Some(element.into_any_element());
        self
    }

    /// Said under the box, unless there is an error.
    #[must_use]
    pub fn help(mut self, text: impl Into<SharedString>) -> Self {
        self.help = Some(text.into());
        self
    }

    /// What is wrong with the text, said under the box.
    #[must_use]
    pub fn error(mut self, text: impl Into<SharedString>) -> Self {
        self.error = Some(text.into());
        self
    }

    /// A cross empties it.
    #[must_use]
    pub fn clears(mut self) -> Self {
        self.clears = true;
        self
    }

    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The button at the end of the box: a cross, or a secret's eye.
    fn button(&self, cx: &App) -> Option<IconButton> {
        let input = self.input.read(cx);
        if !input.availability.is_enabled() || input.is_read_only() {
            return None;
        }
        let field = self.input.clone();
        let reveal = part(&input.id, "reveal");
        let reveal = match input.line.mask() {
            Mask::Bullets => IconButton::new(reveal, Icon::Visibility, t("common.show")),
            Mask::Revealed => IconButton::new(reveal, Icon::VisibilityOff, t("common.hide")),
            Mask::Plain if self.clears && !input.text().is_empty() => {
                let clear =
                    IconButton::new(part(&input.id, "clear"), Icon::Close, t("common.clear"));
                return Some(clear.on_click(move |_, window, cx| {
                    field.update(cx, |input, cx| input.edit(cx, |line| line.set_text("")));
                    window.focus(&field.read(cx).focus); // to type what is looked for instead
                }));
            }
            Mask::Plain => return None,
        };
        Some(reveal.on_click(move |_, _, cx| {
            field.update(cx, |input, cx| input.reveal_or_hide(cx));
        }))
    }

    /// What is said under the box: the error, or the help.
    fn said(&self, palette: &Palette) -> Option<Div> {
        let (text, color) = match (&self.error, &self.help) {
            (Some(error), _) => (error, palette.ink(Role::Danger)),
            (None, Some(help)) => (help, palette.fg_dim),
            (None, None) => return None,
        };
        let said = div().text_size(px(SMALL)).line_height(px(SMALL * 1.35));
        Some(said.text_color(color).child(text.clone()))
    }

    /// The box, with the line in it.
    fn field(self, colors: &BoxLook, cx: &App) -> Div {
        let (button, typed) = (self.button(cx), self.input.clone());
        let field = row()
            .relative()
            .gap_2()
            .h(px(CONTROL))
            .pl(px(10.0))
            .pr(px(if button.is_some() { 0.0 } else { 10.0 }))
            .rounded(px(ROUND))
            .border_1()
            .border_color(colors.edge)
            .bg(colors.fill)
            .text_size(px(TEXT))
            .text_color(colors.text)
            .children(self.content(colors.dim))
            .children(button);
        let input = typed.read(cx);
        if input.availability.is_enabled() {
            typed_in(field, &typed, &input.focus)
        } else {
            field
        }
    }

    /// The box's content, with `dim` for what isn't the text.
    fn content(self, dim: Hsla) -> Vec<AnyElement> {
        let line = LineElement {
            input: self.input,
            hint: self.hint,
        };
        let line = div()
            .flex_1()
            .min_w_0()
            .line_height(px(TEXT * 1.5))
            .child(line);
        let icon = self
            .icon
            .map(|icon| small_icon(icon, dim).into_any_element());
        let suffix = self
            .suffix
            .map(|text| div().flex_none().text_color(dim).child(text));
        let parts = [self.before, icon, Some(line.into_any_element())];
        let parts = parts.into_iter().flatten();
        let parts = parts.chain(suffix.map(IntoElement::into_any_element));
        parts.chain(self.after).collect()
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        crate::located::note_text(&self.input, cx);
        let input = self.input.read(cx);
        let id = input.id.clone();
        let edge = if self.error.is_some() {
            Some(palette.red)
        } else {
            input.focus.is_focused(window).then_some(palette.primary)
        };
        let colors = box_look(input.availability, edge, palette);
        let (said, width) = (self.said(palette), self.width);
        let label = self.label.clone().map(|text| {
            let label = div().text_size(px(SMALL)).text_color(colors.dim);
            label.child(text)
        });
        let field = self.field(&colors, cx);
        column()
            .gap(px(4.0))
            .min_w_0()
            .map(|field| match width {
                Some(width) => field.w(px(width)),
                None => field.w_full(),
            })
            .children(label)
            .child(field.located(id))
            .children(said)
    }
}

/// Gives the box the keyboard and the pointer.
fn typed_in(field: Div, input: &Entity<TextInput>, focus: &FocusHandle) -> Div {
    let place = Place::default();
    let (keys, press) = (input.clone(), input.clone());
    place
        .answers(field)
        .child(place.tracker())
        .track_focus(focus)
        .tab_index(0)
        .cursor_text()
        .on_key_down(move |event, _, cx| keys.update(cx, |input, cx| input.key(event, cx)))
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            window.prevent_default(); // it takes the keyboard itself
            press.update(cx, |input, cx| input.pressed(event, window, cx));
        })
        .on_mouse_down_out({
            let focus = focus.clone();
            move |_, window, _| {
                // A click on nothing leaves the field too; one on another control moves the keyboard there.
                if focus.is_focused(window) {
                    window.blur();
                }
            }
        })
}

/// The search box of a list: the view saves what is in it when it is left or submitted ([`super::InputEvent`]).
pub fn search_field(input: &Entity<TextInput>, hint: impl Into<SharedString>) -> TextField {
    TextField::new(input).hint(hint).icon(Icon::Search).clears()
}
