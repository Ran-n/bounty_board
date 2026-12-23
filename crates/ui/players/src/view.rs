/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.970009
+ Revised: 	2026/12/20 15:43:37.123881
*/

//! How the tab is drawn: "Add player" over the cards, and a card's parts in `header`, `account`, `details`, `countries`,
//! `alerts` and `rules`.

pub(crate) mod account;
pub(crate) mod alerts;
mod countries;
pub(crate) mod details;
pub(crate) mod header;
pub(crate) mod rules;

use crate::{card::Card, tab::PlayersTab};
use bounty_board_i18n::t;
use bounty_board_players::CardWidth;
use bounty_board_ui_shared::{
    Icon, Located, Role,
    controls::{Button, CardList, card, empty_state, loading_state},
    style::{SMALL, column, note, row},
    theme,
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px,
};

/// The room between the parts of a card, and between two fields side by side.
const GAP: f32 = 12.0;
/// The room between two cards.
const BETWEEN: f32 = 10.0;

/// Something that failed or is missing, in words, in the danger colour.
fn wrong(text: String, cx: &App) -> Div {
    div()
        .min_w_0()
        .text_size(px(SMALL))
        .line_height(px(SMALL * 1.4))
        .text_color(theme::active(cx).ink(Role::Danger))
        .child(text)
}

/// `cells` in rows of `across`, all equally wide.
fn grid(cells: Vec<AnyElement>, across: usize) -> Div {
    let mut cells = cells.into_iter().peekable();
    let mut rows = Vec::new();
    while cells.peek().is_some() {
        let cells = cells.by_ref().take(across);
        let cells = cells.map(|cell| div().flex_1().min_w_0().child(cell));
        rows.push(row().items_start().gap(px(GAP)).children(cells));
    }
    column().gap(px(GAP)).children(rows)
}

impl PlayersTab {
    fn top(&self, cx: &Context<Self>) -> Div {
        let add = Button::new("players-add", t("players.add"))
            .primary()
            .icon(Icon::PersonAddAlt1)
            .enabled(!self.adding)
            .on_click(cx.listener(|tab, _, _, cx| tab.add(cx)));
        row()
            .flex_none()
            .flex_wrap()
            .gap(px(GAP))
            .child(add)
            .child(note(t("players.note"), cx).min_w_0())
    }

    /// What is said when there is no card.
    pub(crate) fn nothing(&self) -> Option<String> {
        (self.loaded && self.cards.is_empty()).then(|| t("players.empty"))
    }

    /// The card at `index` of the list.
    fn draw_card(&self, index: usize, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(shown) = self.cards.get(index) else {
            return div().into_any_element(); // deleted since the list was laid out
        };
        let width = CardWidth::in_window(window.viewport_size().width.into());
        let body = self.body(shown, width, cx);
        div()
            .w_full()
            .pb(px(BETWEEN))
            .child(body.located(format!("player-{}", shown.id)))
            .into_any_element()
    }

    fn body(&self, shown: &Card, width: CardWidth, cx: &Context<Self>) -> Div {
        card(cx)
            .gap(px(GAP))
            .child(self.header(shown, width, cx))
            .children(
                self.sign_in_problem(shown).map(|problem| {
                    wrong(problem, cx).located(format!("player-{}-problem", shown.id))
                }),
            )
            .children(self.token_row(shown))
            .child(self.details(shown, width, cx))
            .child(self.alerts_row(shown, width, cx))
            .child(self.rules_section(shown, cx))
    }
}

impl Render for PlayersTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if !self.loaded {
            loading_state(cx).into_any_element()
        } else if let Some(nothing) = self.nothing() {
            empty_state(nothing, Icon::GroupOutlined, cx).into_any_element()
        } else {
            let tab = cx.entity();
            CardList::new("players", &self.list, move |index, window, cx| {
                tab.update(cx, |tab, cx| tab.draw_card(index, window, cx))
            })
            .into_any_element()
        };
        column()
            .size_full()
            .gap(px(BETWEEN))
            .child(self.top(cx))
            .child(content)
    }
}
