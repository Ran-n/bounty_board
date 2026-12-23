/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:18.441407
+ Revised: 	2026/12/22 15:38:04.243107
*/

//! The small parts the details of a store event are made of.

use crate::{
    Role,
    controls::{Meter, SelectableText, spinner},
    style::{TEXT, column, note, row},
    theme,
};
use bounty_board_i18n::t;
use bounty_board_stores::{Entrants, Fact};
use gpui::{App, Div, FontWeight, ParentElement, Styled, div, px};

/// Width of the players-in count's bar.
const ENTRANTS_WIDTH: f32 = 240.0;
/// Fits the longest fact name, "Téléphone de la boutique" (fr: 135 px), on one line.
pub const LABEL_WIDTH: f32 = 140.0;
const RING: f32 = 14.0;

/// The colour of the players-in count and its bar: grey once the event is full.
pub(super) fn count_role(shown: &Entrants) -> Role {
    if shown.full { Role::Removed } else { Role::New }
}

/// The players-in count, big, out of the places when the store shows them, over a bar that fills up.
pub(super) fn entrants(shown: &Entrants, cx: &App) -> Div {
    let palette = theme::active(cx);
    let color = palette.role(count_role(shown));
    let big = div()
        .text_size(px(30.0))
        .line_height(px(34.0))
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(shown.count.clone());
    // `drop` sets it down on the big number's own line
    let beside = |text: String, size: f32, drop: f32| {
        let words = div().text_size(px(size)).line_height(px(size * 1.3));
        words.pb(px(drop)).text_color(palette.fg_dim).child(text)
    };
    let places = shown.places.clone().map(|places| {
        let places = beside(places, 18.0, 3.0);
        places.font_weight(FontWeight::SEMIBOLD)
    });
    let count = div()
        .flex()
        .items_end()
        .gap(px(6.0))
        .child(big)
        .children(places)
        .child(beside(t("details.players_in"), TEXT, 5.0));
    let bar = shown.filled.map(|filled| Meter {
        filled,
        color,
        width: ENTRANTS_WIDTH,
    });
    column().gap(px(4.0)).child(count).children(bar)
}

/// Each fact beside its name, its value to be selected and copied.
pub(super) fn facts(id: &str, facts: &[Fact], cx: &App) -> Vec<Div> {
    let dim = theme::active(cx).fg_dim;
    let drawn = |(at, fact): (usize, &Fact)| {
        let name = div()
            .flex_none()
            .w(px(LABEL_WIDTH))
            .text_color(dim)
            .child(fact.name.clone());
        let value = SelectableText::new(format!("{id}-{at}"), fact.value.clone());
        let value = div().flex_1().min_w_0().child(value);
        div().flex().items_start().gap_2().child(name).child(value)
    };
    facts.iter().enumerate().map(drawn).collect()
}

pub(super) fn heading(text: &str) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.to_owned())
}

/// Over the changes TCG+ logged.
pub(super) fn changes_title() -> String {
    t("details.changes")
}

/// While the event is read for the first time.
pub(super) fn waiting_words() -> String {
    t("details.loading")
}

pub(super) fn working(cx: &App) -> Div {
    let dim = theme::active(cx).fg_dim;
    row()
        .gap_2()
        .child(spinner(RING, dim, cx))
        .child(note(waiting_words(), cx))
}
