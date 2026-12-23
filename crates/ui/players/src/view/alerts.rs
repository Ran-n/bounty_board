/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.615952
+ Revised: 	2026/12/20 15:43:36.864469
*/

//! Where the player gets the alerts about their own events: a switch for email and one for Telegram, each with where to
//! send while it is on, then "Send test" and what is missing or went wrong.

use super::{
    GAP,
    details::{LABEL_ROOM, drawn, field_with, plain_field},
    wrong,
};
use crate::{
    card::{ADDRESS, CHAT, Card, Test, part},
    tab::PlayersTab,
};
use bounty_board_i18n::t;
use bounty_board_players::CardWidth;
use bounty_board_settings::Switch as Setting;
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{Button, IconButton, Switch},
    style::{CONTROL, column, row},
};
use gpui::{AnyElement, App, Context, Div, IntoElement, ParentElement, Styled, div, px};

/// The name of each switch and of the field beside it.
pub(crate) const CHANNELS: [(&str, &str); 2] =
    [("email_alerts", ADDRESS), ("telegram_alerts", CHAT)];

/// What the switch called `name` is for.
pub(crate) fn switch_label(name: &str) -> String {
    if name == "email_alerts" {
        t("players.email_alerts")
    } else {
        t("players.telegram_alerts")
    }
}

/// What each channel that is on still needs, in words; nothing when nothing is missing.
pub(crate) fn missing_text(shown: &Card) -> Option<String> {
    let missing: Vec<String> = shown.player.alerts_missing().into_iter().map(t).collect();
    (!missing.is_empty()).then(|| missing.join(" · "))
}

/// Whether there is anywhere to send a test to, as far as the switches stored say.
pub(crate) fn offers_test(shown: &Card) -> bool {
    shown.player.alerts_on()
}

impl PlayersTab {
    pub(super) fn alerts_row(&self, shown: &Card, width: CardWidth, cx: &Context<Self>) -> Div {
        let any_open = CHANNELS.iter().any(|(switch, _)| shown.is_on(switch));
        let halves = CHANNELS.map(|(switch, field)| {
            // Side by side the two switches stay level, whichever of them has its field.
            let lowered = if width.halves() {
                any_open
            } else {
                shown.is_on(switch)
            };
            let top = if lowered { LABEL_ROOM } else { 0.0 };
            let switch = div()
                .pt(px(top))
                .flex_none()
                .child(Self::channel(shown, switch, cx));
            let field = self.channel_field(shown, field, cx);
            row()
                .flex_1()
                .min_w_0()
                .items_start()
                .gap(px(GAP))
                .child(switch)
                .children(field)
        });
        let halves = if width.halves() {
            row().items_start().gap(px(GAP)).children(halves)
        } else {
            column().gap(px(8.0)).children(halves)
        };
        column()
            .gap(px(8.0))
            .child(halves)
            .children(offers_test(shown).then(|| Self::test_line(shown, cx)))
    }

    fn channel(shown: &Card, name: &'static str, cx: &Context<Self>) -> Div {
        let id = shown.id;
        let switch = Switch::new(part(id, name), switch_label(name), shown.is_on(name))
            .enabled(!shown.alerts.switching.contains_key(name))
            .on_change(cx.listener(move |tab, on: &bool, _, cx| {
                tab.switch((id, name), Setting::from(*on), cx);
            }));
        row().h(px(CONTROL)).child(switch)
    }

    /// Where the channel sends to, while it is on.
    fn channel_field(&self, shown: &Card, name: &str, cx: &Context<Self>) -> Option<AnyElement> {
        let (switch, _) = CHANNELS.into_iter().find(|(_, field)| *field == name)?;
        if !shown.is_on(switch) {
            return None;
        }
        let field = drawn(shown.field(name)?, cx);
        let drawn = if name == CHAT {
            field_with(name, field, self.detect(shown, cx), cx)
        } else {
            plain_field(name, field, cx)
        };
        Some(div().flex_1().min_w_0().child(drawn).into_any_element())
    }

    fn detect(&self, shown: &Card, cx: &Context<Self>) -> IconButton {
        let id = shown.id;
        let asking = shown.alerts.detector.read(cx).is_asking();
        IconButton::new(
            part(id, "detect"),
            Icon::Search,
            t("settings.channels.detect"),
        )
        .enabled(!asking)
        .on_click(cx.listener(move |tab, _, _, cx| tab.detect_chat(id, cx)))
    }

    fn test_line(shown: &Card, cx: &Context<Self>) -> Div {
        let id = shown.id;
        let test = Button::new(part(id, "test"), t("players.send_test"))
            .quiet()
            .icon(Icon::Send)
            .busy(matches!(shown.alerts.test, Test::Sending))
            .on_click(cx.listener(move |tab, _, _, cx| tab.send_test(id, cx)));
        let said = [
            ("missing", missing_text(shown)),
            ("test_problem", shown.alerts.test.problem()),
        ];
        let said = said.into_iter().filter_map(|(name, text)| {
            let text = wrong(text?, cx as &App).located(part(id, name));
            Some(text.into_any_element())
        });
        row().flex_wrap().gap(px(GAP)).child(test).children(said)
    }
}
