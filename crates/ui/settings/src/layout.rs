/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:18.283493
+ Revised: 	2026/12/20 17:09:08.691209
*/

//! How the sections lay their controls out.

use bounty_board_ui_shared::{
    Located,
    controls::Switch,
    style::{SMALL, column, row},
};
use gpui::{AnyElement, App, Div, IntoElement, ParentElement, Pixels, Styled, Window, div, px};

/// How wide a number's field is, a text's, and a chosen language's.
pub(crate) const NUMBER: f32 = 200.0;
pub(crate) const TEXT: f32 = 320.0;
pub(crate) const NARROW: f32 = 260.0;

/// The window widths from which the switches stand in two and in three columns.
const TWO_COLUMNS: f32 = 768.0;
const THREE_COLUMNS: f32 = 1200.0;

/// In how many columns the switches stand in a window this wide.
pub(crate) fn switch_columns(window: Pixels) -> u16 {
    if window >= px(THREE_COLUMNS) {
        3
    } else if window >= px(TWO_COLUMNS) {
        2
    } else {
        1
    }
}

/// Switches in as many columns as the window has room for, filled left to right.
pub(crate) fn switch_grid(switches: Vec<Switch>, window: &Window) -> impl IntoElement + use<> {
    let cells = switches
        .into_iter()
        .map(|switch| div().min_w_0().flex().child(switch));
    let columns = switch_columns(window.viewport_size().width);
    div()
        .grid()
        .grid_cols(columns)
        .gap_x(px(12.0))
        .gap_y(px(4.0))
        .children(cells)
        .located("settings-switches")
}

/// Fields side by side, going to another line where there is no room. What is said under one moves no other.
pub(crate) fn fields(fields: impl IntoIterator<Item = AnyElement>) -> Div {
    row()
        .items_start()
        .flex_wrap()
        .gap_x(px(12.0))
        .gap_y(px(8.0))
        .children(fields)
}

/// A field with its buttons beside its box, whatever is said under it, or on another line where there is no room. The
/// label stands over them all, so the buttons need none of its room.
pub(crate) fn labelled(label: String, fields: Div, cx: &App) -> Div {
    let dim = bounty_board_ui_shared::theme::active(cx).fg_dim;
    let label = div().text_size(px(SMALL)).text_color(dim).child(label);
    column().gap(px(4.0)).child(label).child(fields)
}

/// Chips side by side, going to another line where there is no room.
pub(crate) fn chips(chips: impl IntoIterator<Item = AnyElement>) -> Div {
    row().flex_wrap().gap(px(6.0)).children(chips)
}

/// A note that goes to another line at its spaces alone. gpui also breaks a line before any sign that is no letter, and
/// left a closing quotation mark alone on a line of its own.
pub(crate) fn note_by_words(text: &str, cx: &App) -> Div {
    let word = |word: &str| div().max_w_full().child(word.to_owned());
    row()
        .flex_wrap()
        .text_size(px(SMALL))
        .line_height(px(SMALL * 1.4))
        .text_color(bounty_board_ui_shared::theme::active(cx).fg_dim)
        .children(text.split_inclusive(' ').map(word))
}

/// One channel's controls, under each other.
pub(crate) fn group() -> Div {
    column().gap_2()
}

/// A line between two groups of one section.
pub(crate) fn rule(cx: &App) -> Div {
    let edge = bounty_board_ui_shared::theme::active(cx).outline;
    div().w_full().h(px(1.0)).my(px(4.0)).bg(edge)
}

/// A name in an element's ID: "North America" is `north-america`.
pub(crate) fn slug(name: &str) -> String {
    name.to_lowercase().replace(' ', "-")
}
