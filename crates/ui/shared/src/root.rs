/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.748276
+ Revised: 	2026/12/20 02:48:13.748276
*/

//! What holds a whole window: the app's, and a page's of the UI tests.

use crate::{
    begin_frame,
    controls::{hear_tab, ring_leaves_with_a_click},
    icons, messages, style,
};
use gpui::{App, IntoElement, ParentElement, Styled, Window};

/// Makes the app ready to draw with this crate; once, before the first window.
pub fn install(cx: &mut App) {
    icons::install(cx);
    hear_tab(cx);
}

/// `content` filling the window in the theme's colours, with the messages over it.
/// The outermost element of a window's root view.
pub fn root<C: IntoElement>(
    content: C,
    window: &Window,
    cx: &mut App,
) -> impl IntoElement + use<C> {
    begin_frame(window, cx);
    let messages = messages::messages(cx);
    let page = style::page(cx).relative().child(content);
    ring_leaves_with_a_click(page).child(messages)
}
