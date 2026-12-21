/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:40.273790
+ Revised: 	2026/12/20 15:29:40.273790
*/

//! The saved players on a tournament's card: who is going, and the strip that marks them and copies their details.

use super::TournamentPanels;
use crate::{
    Located, clipboard,
    controls::{Button, ChipTone, IconButton, StatusChip, panel},
    icons::{Icon, icon},
    style::{SMALL, column, row},
    theme,
};
use bounty_board_core::words::words;
use bounty_board_i18n::{shared, t, t_with};
use bounty_board_players::{PLAYER_FIELDS, Player, player_field_label};
use gpui::{
    AnyElement, App, Div, Entity, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, px,
};
use std::collections::BTreeSet;

/// Who is going (by handle, in saved order), read-only; `None` when nobody is, so the card stays short.
pub fn going_line(
    id: &str,
    players: &[Player],
    going: &BTreeSet<i64>,
    cx: &App,
) -> Option<AnyElement> {
    let names = going_names(players, going)?;
    let dim = theme::active(cx).fg_dim;
    let names = div()
        .flex_1()
        .min_w_0()
        .font_weight(FontWeight::SEMIBOLD)
        .child(names);
    let line = row()
        .gap(px(4.0))
        .text_size(px(SMALL))
        .child(icon(Icon::ConfirmationNumberOutlined, 16.0, dim))
        .child(div().flex_none().child(t("going.label")))
        .child(names);
    Some(line.located(id.to_owned()).into_any_element())
}

fn going_names(players: &[Player], going: &BTreeSet<i64>) -> Option<String> {
    let is_going = |player: &&Player| player.id.is_some_and(|id| going.contains(&id));
    let names: Vec<String> = players
        .iter()
        .filter(is_going)
        .map(Player::handle)
        .collect();
    (!names.is_empty()).then(|| words().listed(names))
}

/// Opens (or hides) the players' strip, where who is going gets marked.
pub fn going_button(
    id: impl Into<SharedString>,
    open: impl Into<crate::controls::Availability>,
) -> Button {
    let words = if open.into().is_enabled() {
        "card.hide_going"
    } else {
        "card.going"
    };
    Button::new(id, t(words))
        .quiet()
        .icon(Icon::ConfirmationNumberOutlined)
        .tooltip(t("card.going_tip"))
}

/// Saved players: a chip to mark each one as going, and one click per detail to copy it into the registration form.
/// Its parts are called `strip-<tournament>-…`.
#[derive(IntoElement)]
pub struct PlayerStrip {
    regional_id: i64,
    players: Vec<Player>,
    going: BTreeSet<i64>,
    panels: Entity<TournamentPanels>,
}

impl PlayerStrip {
    pub(super) fn new(
        regional_id: i64,
        (players, going): (&[Player], BTreeSet<i64>),
        panels: Entity<TournamentPanels>,
    ) -> Self {
        Self {
            regional_id,
            players: players.to_vec(),
            going,
            panels,
        }
    }

    fn header(&self) -> Div {
        let title = div()
            .flex_1()
            .min_w_0()
            .font_weight(FontWeight::SEMIBOLD)
            .child(t("players.strip.title"));
        let (id, panels) = (self.regional_id, self.panels.clone());
        let close = IconButton::new(format!("strip-{id}-close"), Icon::Close, t("common.close"));
        let close = close.on_click(move |_, _, cx| {
            panels.update(cx, |panels, cx| panels.hide_players(id, cx));
        });
        row().gap_2().child(title).child(close)
    }

    fn player(&self, player: &Player) -> Option<Div> {
        let (regional, id) = (self.regional_id, player.id?);
        let going = self.going.contains(&id);
        let name = div()
            .min_w_0()
            .text_size(px(crate::style::TEXT))
            .font_weight(FontWeight::SEMIBOLD)
            .child(player.display_name());
        let (tone, hint) = if going {
            (ChipTone::Picked, "going.unmark")
        } else {
            (ChipTone::Quiet, "going.mark")
        };
        let panels = self.panels.clone();
        let label = (Icon::ConfirmationNumberOutlined, t("going.chip"));
        let chip = StatusChip::new(format!("strip-{regional}-{id}-going"), label, tone)
            .tooltip(t_with(hint, &[("name", &player.handle())]))
            .on_click(move |_, _, cx| {
                panels.update(cx, |panels, cx| {
                    panels.set_going((regional, id), (!going).into(), cx);
                });
            });
        let details = copied_details(player).into_iter().enumerate();
        let details =
            details.map(|(at, detail)| detail.chip(format!("strip-{regional}-{id}-{at}")));
        let drawn = column()
            .gap(px(4.0))
            .child(row().flex_wrap().gap_2().child(name).child(chip))
            .child(row().flex_wrap().gap(px(6.0)).children(details));
        Some(drawn)
    }
}

impl RenderOnce for PlayerStrip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let players: Vec<Div> = self
            .players
            .iter()
            .filter_map(|player| self.player(player))
            .collect();
        let none = self
            .players
            .is_empty()
            .then(|| div().child(t("players.strip.none")));
        panel(cx)
            .mt(px(4.0))
            .gap(px(8.0))
            .text_size(px(SMALL))
            .child(self.header())
            .children(none)
            .children(players)
    }
}

/// A detail a registration form asks for.
#[derive(Debug, PartialEq, Eq)]
struct Detail {
    label: String,
    value: String,
}

impl Detail {
    fn chip(self, id: String) -> StatusChip {
        let Self { label, value } = self;
        let shown = t_with("common.labelled", &[("label", &label), ("value", &value)]);
        let lower = label.to_lowercase();
        let hint = t_with(
            "common.copy_what",
            &[("what", &label), ("what_lower", &lower)],
        );
        StatusChip::new(id, (Icon::ContentCopy, shown), ChipTone::Quiet)
            .tooltip(hint)
            .on_click(move |_, _, cx| clipboard::copy(value.clone(), &label, cx))
    }
}

/// What can be copied of the player: their full name and full phone first, then each field that is filled in.
fn copied_details(player: &Player) -> Vec<Detail> {
    let code = player.phone_country_code();
    let phone = if code.is_empty() {
        String::new()
    } else {
        player.full_phone()
    };
    let whole = [
        (t("players.full_name"), player.full_name()),
        (t("players.full_phone"), phone),
    ];
    let field = |name: &&str| {
        let value = match *name {
            "phone_country_code" => code.clone(),
            name => player.text_field(name).unwrap_or_default().to_owned(),
        };
        (player_field_label(shared(), name), value)
    };
    let fields = PLAYER_FIELDS.iter().map(field);
    let details = whole.into_iter().chain(fields);
    details
        .filter(|(_, value)| !value.is_empty())
        .map(|(label, value)| Detail { label, value })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Detail, copied_details, going_names};
    use bounty_board_players::Player;
    use std::collections::BTreeSet;

    fn ana() -> Player {
        Player {
            id: Some(1),
            first_name: "Ana".to_owned(),
            last_name: "Lago".to_owned(),
            username: "ana_op".to_owned(),
            ..Player::default()
        }
    }

    fn details(player: &Player) -> Vec<(String, String)> {
        bounty_board_i18n::choose("en");
        let details = copied_details(player).into_iter();
        details
            .map(|Detail { label, value }| (label, value))
            .collect()
    }

    fn pair(label: &str, value: &str) -> (String, String) {
        (label.to_owned(), value.to_owned())
    }

    #[test]
    fn unit_only_what_is_filled_in_can_be_copied_the_whole_name_and_phone_first() {
        assert_eq!(details(&Player::default()), []);
        let mut ana = ana();
        ana.phone = "600 000 000".to_owned();
        let without_code = details(&ana);
        assert!(
            !without_code.iter().any(|(label, _)| label == "Full phone"),
            "no country, no whole number: {without_code:?}"
        );
        ana.phone_country = "ES".to_owned();
        assert_eq!(
            details(&ana),
            [
                pair("Full name", "Ana Lago"),
                pair("Full phone", "+34 600 000 000"),
                pair("First name", "Ana"),
                pair("Last name", "Lago"),
                pair("Username", "ana_op"),
                pair("Phone country code", "+34"),
                pair("Phone", "600 000 000"),
            ]
        );
    }

    #[test]
    fn unit_who_is_going_is_named_by_handle_in_saved_order() {
        bounty_board_i18n::choose("en");
        let bo = Player {
            id: Some(2),
            first_name: "Bo".to_owned(),
            ..Player::default()
        };
        let players = [ana(), bo];
        let names = |going: &[i64]| going_names(&players, &going.iter().copied().collect());
        assert_eq!(names(&[]), None);
        assert_eq!(names(&[2, 1]).as_deref(), Some("ana_op, Bo"));
        assert_eq!(names(&[9]), None, "a player that is gone");
        assert_eq!(going_names(&[], &BTreeSet::from([1])), None);
    }
}
