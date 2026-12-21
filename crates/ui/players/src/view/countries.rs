/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.683133
+ Revised: 	2026/12/20 17:27:33.841520
*/

//! The two fields of a card that begin with a country to pick: the phone, whose number follows its country's dialling
//! code, and the country itself, which is picked and never typed.

use super::{
    details::{LABEL_ROOM, at_the_end, at_the_start, field_with, hint_of, label_of, labelled},
    wrong,
};
use crate::{
    card::{Card, part},
    tab::PlayersTab,
};
use bounty_board_events::phone_countries::{PhoneCountry, country_named, phone_country};
use bounty_board_i18n::t;
use bounty_board_ui_shared::{
    Located,
    controls::{Clamped, Dropdown, IconButton, tip},
    fields::{TextField, Wording},
    flags::flag_image,
    style::{CONTROL, ROUND, SMALL, TEXT, column, row},
    theme::{self, mix},
};
use gpui::{
    App, Context, Div, InteractiveElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, div, px,
};
use std::rc::Rc;

/// A closed country picker: as narrow as its flag and its arrow.
const PICKER: f32 = 74.0;
/// What the picker takes of the box it is in, past the box's own edge.
const PICKER_ROOM: f32 = PICKER - 11.0;

/// The room between the picker and what it is about.
const AFTER_PICKER: f32 = 8.0;

impl PlayersTab {
    /// The phone: its country's flag, dialling code and number.
    pub(super) fn phone(&self, shown: &Card, copy: IconButton, cx: &Context<Self>) -> Option<Div> {
        let field = shown.field("phone")?;
        let id = shown.id;
        let picked = phone_country(shown.phone_country_code());
        let dim = theme::active(cx).fg_dim;
        let before = row()
            .flex_none()
            .child(div().flex_none().w(px(PICKER_ROOM)))
            .children(picked.map(|country| {
                let code = div().pl(px(AFTER_PICKER)).text_color(dim);
                code.child(country.dial_code())
            }));
        let number = field.read(cx);
        let problem = shown.phone_country.problem.as_ref();
        let problem = number.error().or_else(|| problem.map(Wording::text));
        let mut typed = TextField::new(number.input()).before(before);
        if let Some(problem) = &problem {
            typed = typed.error(problem.clone());
        }
        let picker = self
            .picker(part(id, "phone_country"), picked)
            .tooltip(t("players.phone_country"))
            .on_pick(cx.listener(move |tab, code: &str, _, cx| {
                tab.pick_phone_country(id, code, cx);
            }));
        let picker = with_globe(picker, picked, cx);
        let over = div().absolute().top(px(LABEL_ROOM)).left_0();
        let field = field_with("phone", typed, copy, cx).relative();
        let marked = div().absolute().top(px(LABEL_ROOM)).left_0().w_full();
        Some(
            field
                .child(over.child(at_the_start(picker)))
                .children(problem.map(|_| marked.child(red_edge(cx)))),
        )
    }

    /// The country, which is picked and never typed, so it is always one of the list.
    pub(super) fn country(
        &self,
        shown: &Card,
        copy: IconButton,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let field = shown.field("country")?;
        let id = shown.id;
        let saving = field.read(cx);
        let name = saving.input().read(cx).text().to_owned();
        let picked = country_named(&name);
        let chosen = field.clone();
        let picker = self
            .picker(part(id, "country"), picked)
            .tooltip(t("players.pick_country"))
            .on_pick(move |code, _, cx| {
                if let Some(country) = phone_country(code) {
                    chosen.update(cx, |field, cx| field.fill(country.name, cx));
                }
            });
        let problem = saving.error();
        let shown = div()
            .relative()
            .w_full()
            .child(named(part(id, "country-name"), name, cx))
            .child(at_the_start(with_globe(picker, picked, cx)))
            .child(at_the_end(copy))
            .children(problem.is_some().then(|| red_edge(cx)));
        let under = problem.map(|problem| wrong(problem, cx).line_height(px(SMALL * 1.35))); // as under a typed field
        let content = column().gap(px(4.0)).child(shown).children(under);
        Some(labelled(&label_of("country"), content, cx))
    }

    /// A flag and an arrow that open the list of countries; the phone's say their dialling codes.
    fn picker(&self, id: String, picked: Option<&PhoneCountry>) -> Dropdown {
        let countries = &self.countries;
        let choices = if id.ends_with("phone-country") {
            &countries.codes
        } else {
            &countries.names
        };
        let code = picked.map_or("", |country| country.code);
        let search = Rc::clone(&countries.search);
        Dropdown::new(id, choices.clone(), code)
            .width(PICKER)
            .search_hint(t("players.search_country"))
            .searched_by(t("players.no_country"), move |query, choice| {
                search.finds(query, &choice.key)
            })
    }
}

/// Marks a box as wrong, over the picker at its start, which has an edge of its own.
fn red_edge(cx: &App) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(px(CONTROL))
        .rounded(px(ROUND))
        .border_1()
        .border_color(theme::active(cx).red)
}

/// `picker` with a globe where the flag of the country picked would be.
fn with_globe(picker: Dropdown, picked: Option<&PhoneCountry>, cx: &App) -> Div {
    let globe = picked.is_none().then(|| {
        let globe = flag_image("", cx).absolute().left(px(11.0));
        globe.top_0().h(px(CONTROL))
    });
    div().relative().child(picker).children(globe)
}

/// The box of the picked country's name, which looks like any field's; or what to do when there is none.
fn named(id: String, name: String, cx: &App) -> Div {
    let palette = theme::active(cx);
    let (words, ink) = match name.as_str() {
        "" => (hint_of("country"), palette.hint()),
        _ => (name, palette.fg.into()),
    };
    let text = div()
        .id(SharedString::from(id.clone()))
        .flex_1()
        .min_w_0()
        .text_color(ink)
        .child(Clamped::new(words.clone(), 1))
        .tooltip(tip(words));
    row()
        .w_full()
        .h(px(CONTROL))
        .pl(px(PICKER - 1.0 + AFTER_PICKER))
        .pr(px(CONTROL))
        .rounded(px(ROUND))
        .border_1()
        .border_color(mix(palette.fg, palette.outline, 0.12))
        .bg(palette.bg)
        .text_size(px(TEXT))
        .child(text.located(id))
}
