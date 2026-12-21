/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:11.071247
+ Revised: 	2026/12/20 15:29:47.409491
*/

//! Work under way: how far it is, or only that it goes on.

use crate::{
    icons::{Icon, icon},
    motion, theme,
};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Hsla, IntoElement, ParentElement, RenderOnce, Styled,
    Window, div, px, relative,
};
use std::time::Duration;

const TURN: Duration = Duration::from_millis(1600);
const PULSE: Duration = Duration::from_millis(1400);
const HEIGHT: f32 = 6.0;
/// How much of the bar the moving part of an unknown progress takes.
const PART: f32 = 0.3;

/// An hourglass that breathes while something goes on; it stands still where nothing may move.
pub fn spinner(size: f32, color: impl Into<Hsla>, cx: &App) -> AnyElement {
    let mark = icon(Icon::HourglassEmpty, size, color);
    if motion::still(cx) {
        return mark.into_any_element();
    }
    let breathe = Animation::new(TURN).repeat();
    mark.with_animation("spinner", breathe, |mark, at| {
        mark.opacity(0.35 + 0.65 * (1.0 - (2.0 * at - 1.0).abs()))
    })
    .into_any_element()
}

/// How far something is, from 0 to 1; `None` when nobody knows.
#[derive(IntoElement)]
pub struct ProgressBar(pub Option<f32>);

impl RenderOnce for ProgressBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme::active(cx);
        let done = div()
            .absolute()
            .top_0()
            .h_full()
            .rounded(px(HEIGHT / 2.0))
            .bg(palette.primary);
        let bar = match self.0 {
            Some(part) => done
                .left_0()
                .w(relative(part.clamp(0.0, 1.0)))
                .into_any_element(),
            None if motion::still(cx) => {
                let middle = relative((1.0 - PART) / 2.0);
                done.left(middle).w(relative(PART)).into_any_element()
            }
            None => done
                .w(relative(PART))
                .with_animation("progress", Animation::new(PULSE).repeat(), |bar, at| {
                    bar.left(relative(at * (1.0 + PART) - PART))
                })
                .into_any_element(),
        };
        div()
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .rounded(px(HEIGHT / 2.0))
            .overflow_hidden()
            .bg(palette.surface_high)
            .child(bar)
    }
}

/// How full something is, in a colour of its own: the players in, out of the places.
#[derive(IntoElement)]
pub struct Meter {
    /// From 0 to 1.
    pub filled: f32,
    pub color: theme::Color,
    pub width: f32,
}

impl RenderOnce for Meter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        const TALL: f32 = 8.0;
        let full = div()
            .h_full()
            .w(relative(self.filled.clamp(0.0, 1.0)))
            .rounded(px(TALL / 2.0))
            .bg(self.color);
        div()
            .w(px(self.width))
            .max_w_full()
            .h(px(TALL))
            .rounded(px(TALL / 2.0))
            .bg(theme::active(cx).outline)
            .child(full)
    }
}
