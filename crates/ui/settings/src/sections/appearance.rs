/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:20.121491
+ Revised: 	2026/12/20 16:16:03.577499
*/

//! How the app looks and speaks: its language and its colours. The window follows the settings by itself.

use crate::{Services, layout::NARROW};
use bounty_board_i18n::{FLAGS, LANGUAGES, SYSTEM, t, t_with};
use bounty_board_settings::choices::language_choice;
use bounty_board_ui_shared::{
    Located, Palette, Theme,
    controls::{Choice, Dropdown, Tile, section},
    settings::save,
    style::{ROUND_SMALL, SMALL, column, row},
    theme,
};
use gpui::{Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px};

/// The picker's key of "System", which the settings hold as nothing.
pub(crate) const SYSTEM_KEY: &str = "system";
const SWATCH: f32 = 170.0;

pub(crate) struct Appearance {
    services: Services,
}

impl Appearance {
    pub fn new(services: Services) -> Self {
        Self { services }
    }

    /// The language picked by its key in the list; one that can't be saved is told, and the list stays.
    pub fn pick_language(&mut self, key: &str, cx: &mut Context<Self>) {
        let language = if key == SYSTEM_KEY { SYSTEM } else { key };
        let settings = &*self.services.settings;
        let _told = save(
            settings,
            |settings| language.clone_into(&mut settings.language),
            cx,
        );
        cx.notify();
    }

    pub fn pick_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let _told = save(settings, |settings| id.clone_into(&mut settings.theme), cx);
        cx.notify();
    }

    /// The key of the language in force.
    pub fn language(&self) -> &'static str {
        match language_choice(&self.services.settings.current().language) {
            SYSTEM => SYSTEM_KEY,
            code => code,
        }
    }

    fn language_picker(&self, cx: &Context<Self>) -> Dropdown {
        let system = bounty_board_i18n::system_language();
        let pick = cx.listener(|this, key: &str, _, cx| this.pick_language(key, cx));
        Dropdown::new("language", languages(system), self.language())
            .label(t("settings.language.label"))
            .width(NARROW)
            .on_pick(pick)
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

/// "System", with the language it gives on this PC, then every language by its own name, each with its flag.
pub(crate) fn languages(system: &'static str) -> Vec<Choice> {
    let name_of = |code| LANGUAGES.iter().find(|(one, _)| *one == code);
    let given = name_of(system).map_or(system, |(_, name)| name);
    let label = t_with("settings.language.system", &[("language", &given)]);
    let follow = Choice::new(SYSTEM_KEY, label).flag(flag_of(system));
    let each = LANGUAGES.map(|(code, name)| Choice::new(code, name).flag(flag_of(code)));
    std::iter::once(follow).chain(each).collect()
}

fn flag_of(language: &str) -> &'static str {
    let flag = FLAGS.iter().find(|(of, _)| *of == language);
    flag.map_or("", |(_, flag)| flag)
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
        .child(self.language_picker(cx))
        .child(self.swatches(cx))
        .located("settings-appearance")
    }
}
