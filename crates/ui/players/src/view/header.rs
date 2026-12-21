/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.813047
+ Revised: 	2026/12/20 15:43:37.011970
*/

//! The top of a card: who the player is, their TCG+ account, and the menu that deletes them.

use super::GAP;
use crate::{
    card::{Card, part},
    tab::{Asked, PlayersTab},
};
use bounty_board_entries::TcgPlusAccount;
use bounty_board_i18n::{t, t_with};
use bounty_board_players::{CardWidth, Player};
use bounty_board_ui_shared::{
    Icon,
    controls::{Button, Clamped, MenuButton, MenuItem},
    icons::icon,
    style::{HEADING, SMALL, column, row},
    theme,
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, ParentElement, Styled, div,
    prelude::FluentBuilder, px,
};

const AVATAR: f32 = 36.0;

/// What the top right of a card is about.
pub(crate) enum Corner<'a> {
    /// Whether to delete the player: the question stands alone, so that it fits on one line.
    Asking(Asked),
    SignedIn(&'a TcgPlusAccount),
    /// The sign-in window is open for this player.
    Waiting,
    SignedOut,
}

/// Whether to delete `player`, in words.
pub(crate) fn question(player: &Player) -> String {
    let name = player.display_name();
    t_with("players.confirm_delete", &[("name", &name)])
}

fn identity(player: &Player, cx: &App) -> Div {
    let palette = theme::active(cx);
    let letters = player.initials();
    let avatar = row()
        .flex_none()
        .justify_center()
        .size(px(AVATAR))
        .rounded(px(AVATAR / 2.0))
        .bg(palette.primary_soft())
        .font_weight(FontWeight::SEMIBOLD)
        .map(|avatar| match letters.as_str() {
            "" => avatar.child(icon(Icon::Person, 22.0, palette.fg)),
            _ => avatar.child(letters),
        });
    let subline = player.identity_line().map(|line| {
        let line = div().text_size(px(SMALL)).child(Clamped::new(line, 1));
        line.text_color(palette.fg_dim)
    });
    let name = div()
        .text_size(px(HEADING))
        .line_height(px(HEADING * 1.35))
        .font_weight(FontWeight::SEMIBOLD)
        .child(Clamped::new(player.display_name(), 1));
    let names = column().flex_1().min_w_0().child(name).children(subline);
    row().gap(px(GAP)).child(avatar).child(names)
}

impl PlayersTab {
    pub(crate) fn corner(&self, shown: &Card) -> Corner<'_> {
        let asked = self.asked.filter(|asked| asked.player == shown.id);
        if let Some(asked) = asked {
            Corner::Asking(asked)
        } else if let Some(account) = self.accounts.get(&shown.id) {
            Corner::SignedIn(account)
        } else if self.sign_in.waiting == Some(shown.id) {
            Corner::Waiting
        } else {
            Corner::SignedOut
        }
    }

    pub(super) fn header(&self, shown: &Card, width: CardWidth, cx: &Context<Self>) -> Div {
        let corner = self.corner(shown);
        let controls = match corner {
            Corner::Asking(asked) => Self::question(&shown.player, asked, cx),
            _ => self.account_controls(shown, &corner, cx),
        };
        let controls = row()
            .min_w_0()
            .flex_wrap()
            .justify_end()
            .gap(px(8.0))
            .children(controls);
        let identity = identity(&shown.player, cx);
        if width.halves() {
            row()
                .gap(px(GAP))
                .child(identity.flex_1().min_w_0())
                .child(controls)
        } else {
            column().gap(px(8.0)).child(identity).child(controls)
        }
    }

    fn question(player: &Player, asked: Asked, cx: &Context<Self>) -> Vec<AnyElement> {
        let id = asked.player;
        let delete = Button::new(part(id, "delete"), t("common.delete"))
            .danger()
            .icon(Icon::Delete)
            .busy(asked.deleting)
            .on_click(cx.listener(move |tab, _, _, cx| tab.delete(id, cx)));
        let keep = Button::new(part(id, "keep"), t("players.keep"))
            .quiet()
            .enabled(!asked.deleting)
            .on_click(cx.listener(|tab, _, _, cx| tab.ask_to_delete(None, cx)));
        // Where the question takes a line of its own, the two answers stay side by side.
        let answers = row().flex_none().gap(px(8.0)).child(delete).child(keep);
        vec![
            div().min_w_0().child(question(player)).into_any_element(),
            answers.into_any_element(),
        ]
    }

    pub(super) fn more(id: i64, cx: &Context<Self>) -> MenuButton {
        let ask = cx.listener(move |tab, _: &gpui::ClickEvent, _, cx| {
            tab.ask_to_delete(Some(id), cx);
        });
        let delete = MenuItem::new("delete", t("players.delete_menu"), ask);
        let items = vec![delete.icon(Icon::DeleteOutline)];
        MenuButton::new(part(id, "more"), t("players.more_actions"), items)
    }
}
