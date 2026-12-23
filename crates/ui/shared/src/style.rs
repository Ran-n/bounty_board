/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.925891
+ Revised: 	2026/12/20 02:48:13.925891
*/

//! The sizes and text every part of the window shares.

use crate::theme;
use gpui::{App, Div, FontWeight, ParentElement, SharedString, Styled, div, px};

/// The interface's font: on every Windows the app runs on. Japanese falls back to the system's own.
pub const FONT: &str = "Segoe UI";

/// Text sizes: a tab's title, a card's, everything else, notes, badges.
pub const TITLE: f32 = 20.0;
pub const HEADING: f32 = 15.0;
pub const TEXT: f32 = 13.0;
pub const SMALL: f32 = 12.0;
pub const TINY: f32 = 11.0;

/// An icon beside text.
pub const ICON: f32 = 18.0;
/// The height of a button, a field or a dropdown.
pub const CONTROL: f32 = 34.0;
/// Corners: of a badge, a control, a card.
pub const ROUND_SMALL: f32 = 6.0;
pub const ROUND: f32 = 8.0;
pub const ROUND_CARD: f32 = 12.0;
/// How much of its colour a disabled control's text keeps, and how much shows of its fill.
pub const DIMMED: f32 = 0.38;
pub const DIMMED_FILL: f32 = 0.12;

/// A view's base: the page's colour, the interface's font, size and text colour, its children in a column.
pub fn page(cx: &App) -> Div {
    let palette = theme::active(cx);
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(palette.bg)
        .text_color(palette.fg)
        .font_family(FONT)
        .text_size(px(TEXT))
        .line_height(px(TEXT * 1.45))
}

/// A row whose parts line up in the middle.
pub fn row() -> Div {
    div().flex().items_center()
}

pub fn column() -> Div {
    div().flex().flex_col()
}

/// A note: smaller, in the dim colour.
pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(px(SMALL))
        .line_height(px(SMALL * 1.4))
        .text_color(theme::active(cx).fg_dim)
        .child(text.into())
}

/// A card's title.
pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(HEADING))
        .line_height(px(HEADING * 1.35))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}
