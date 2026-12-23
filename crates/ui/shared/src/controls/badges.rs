/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.309521
+ Revised: 	2026/12/20 02:48:10.309521
*/

//! Small labels: statuses, counts and categories.

use super::tip;
use crate::{
    style::{ROUND_SMALL, TINY},
    theme::{self, Role},
};
use gpui::{
    App, Div, FontWeight, InteractiveElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

fn label(text: SharedString) -> Div {
    div()
        .flex_none()
        .rounded(px(ROUND_SMALL))
        .text_size(px(TINY))
        .line_height(px(TINY * 1.35))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .child(text)
}

/// A neutral label.
pub fn badge(text: impl Into<SharedString>, cx: &App) -> Div {
    let palette = theme::active(cx);
    label(text.into())
        .px(px(7.0))
        .py(px(3.0))
        .bg(palette.surface_high)
        .text_color(palette.fg_dim)
}

/// A status: a tint of its colour, with the colour made readable on it for the text.
pub fn role_badge(text: impl Into<SharedString>, role: Role, cx: &App) -> Div {
    let palette = theme::active(cx);
    label(text.into())
        .px(px(7.0))
        .py(px(3.0))
        .bg(palette.tint(role))
        .text_color(palette.ink(role))
}

/// An outlined category (the tournament type): no status colour, so it never reads as NEW or CHANGED.
pub fn tag(text: impl Into<SharedString>, cx: &App) -> Div {
    let palette = theme::active(cx);
    label(text.into())
        .px(px(6.0))
        .py(px(2.0))
        .border_1()
        .border_color(palette.fg_dim)
        .text_color(palette.fg)
}

/// `label` with a hover hint; `id` is unique in the window.
pub fn hinted(
    id: impl Into<SharedString>,
    label: Div,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    label.id(id.into()).tooltip(tip(text))
}

#[cfg(test)]
mod tests {
    use super::{role_badge, tag};
    use crate::theme::{self, Brightness, Role};
    use gpui::{Fill, Hsla, Styled, TestAppContext};

    #[gpui::test]
    fn test_badges_use_active_theme_colours(cx: &mut TestAppContext) {
        for (id, system) in [
            ("gruvbox_light", Brightness::Light),
            ("nord", Brightness::Dark),
        ] {
            cx.update(|cx| {
                theme::activate(id, system, cx);
                let palette = theme::get(id).resolve(system).expect("a palette");
                let mut new = role_badge("NEW", Role::New, cx);
                let style = new.style();
                let tint = Fill::from(palette.tint(Role::New));
                assert_eq!(style.background, Some(tint), "{id}");
                let ink = style.text.as_ref().and_then(|text| text.color);
                assert_eq!(ink, Some(Hsla::from(palette.ink(Role::New))), "{id}");
            });
        }
    }

    #[gpui::test]
    fn test_tournament_type_is_an_outlined_tag_not_a_status_colour(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut tag = tag("Regional", cx);
            let style = tag.style();
            assert_eq!(style.background, None);
            assert!(style.border_color.is_some() && style.border_widths.top.is_some());
        });
    }
}
