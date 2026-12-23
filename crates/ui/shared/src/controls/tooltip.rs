/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:11.646403
+ Revised: 	2026/12/20 11:59:39.093088
*/

//! A hover hint: what an icon does, where a value comes from, or a text that was cut.

use crate::{
    located::note_hint,
    style::{FONT, ROUND_SMALL, SMALL},
    theme,
};
use gpui::{
    AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div, px,
};

/// A longer hint wraps here.
const WIDEST: f32 = 380.0;

pub struct Tip(pub SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        note_hint(&self.0, cx);
        let palette = theme::active(cx);
        div().pt_2().pl_1().child(
            div()
                .max_w(px(WIDEST))
                .px_2()
                .py_1()
                .rounded(px(ROUND_SMALL))
                .bg(palette.fg)
                .text_color(palette.bg)
                .font_family(FONT)
                .text_size(px(SMALL))
                .line_height(px(SMALL * 1.4))
                .child(self.0.clone()),
        )
    }
}

/// The hint builder for an element's `.tooltip(…)`.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}
