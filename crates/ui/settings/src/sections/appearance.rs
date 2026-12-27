/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:20.121491
+ Revised: 	2026/12/27 12:16:10.920714
*/

//! How the app looks and speaks: its language and its colours. The window follows the settings by itself.

use crate::{Services, layout::NARROW};
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    Located, Palette, Theme,
    controls::{Tile, section},
    languages::{Shown, language_picker},
    settings::save,
    style::{ROUND_SMALL, SMALL, column, row},
    theme,
};
use gpui::{Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px};

const SWATCH: f32 = 170.0;

pub(crate) struct Appearance {
    services: Services,
}

impl Appearance {
    pub fn new(services: Services) -> Self {
        Self { services }
    }

    pub fn pick_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let _told = save(settings, |settings| id.clone_into(&mut settings.theme), cx);
        cx.notify();
    }

    fn swatches(&self, cx: &Context<Self>) -> Div {
        let chosen = theme::get(&self.services.settings.current().theme).id;
        let swatch = |theme: &'static Theme| {
            let pick = cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                this.pick_theme(theme.id, cx);
            });
            swatch(theme, chosen).on_click(pick)
        };
        row()
            .flex_wrap()
            .gap(px(10.0))
            .children(theme::THEMES.iter().map(swatch))
    }
}

/// One theme's choice: its palettes in small over its name, edged in the primary colour when it is the chosen one.
fn swatch(theme: &'static Theme, chosen: &str) -> Tile {
    let chosen = theme.id == chosen;
    let previews = [theme.dark, theme.light].into_iter().flatten().map(preview);
    let name = theme.label();
    let content = column()
        .w(px(SWATCH))
        .p_2()
        .gap(px(6.0))
        .items_center()
        .child(row().justify_center().gap_1().children(previews))
        .child(
            div()
                .w_full()
                .text_size(px(SMALL))
                .text_center()
                .child(name.clone()),
        );
    let key = if chosen {
        "settings.theme.selected"
    } else {
        "settings.theme.use"
    };
    Tile::new(format!("theme-{}", theme.id), content)
        .selected(chosen)
        .tooltip(t_with(key, &[("theme", &name)]))
}

/// A palette in small: a line of text and four of its colours, on its page.
fn preview(palette: &'static Palette) -> Div {
    let dots = [palette.primary, palette.green, palette.yellow, palette.red];
    let dot = |color| div().size(px(10.0)).rounded(px(5.0)).bg(color);
    let line = div()
        .h(px(6.0))
        .w(px(44.0))
        .rounded(px(3.0))
        .bg(palette.fg_dim);
    column()
        .gap(px(6.0))
        .p(px(6.0))
        .rounded(px(ROUND_SMALL))
        .border_1()
        .border_color(palette.outline)
        .bg(palette.bg)
        .child(line)
        .child(row().gap(px(2.0)).children(dots.map(dot)))
}

impl Render for Appearance {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        section(
            &t("settings.appearance.title"),
            Some(t("settings.appearance.note")),
            cx,
        )
        .child(language_picker(&self.services.settings, Shown::Named).width(NARROW))
        .child(self.swatches(cx))
        .located("settings-appearance")
    }
}
