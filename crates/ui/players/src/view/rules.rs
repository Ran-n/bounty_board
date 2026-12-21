/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.889852
+ Revised: 	2026/12/20 15:43:37.064854
*/

//! "Enter automatically" on a player's card: a line for each rule, with its place, its weekdays and its event types.

use crate::{
    card::{Card, part},
    rules::{RuleWork, place_of, with_day, with_kind, with_place},
    tab::PlayersTab,
};
use bounty_board_core::store_event_kinds::{ALL_STORE_EVENT_KINDS, OTHER_KIND};
use bounty_board_entries::AutoEntryRule;
use bounty_board_i18n::{label, t};
use bounty_board_players::{RulePlace, rule_places};
use bounty_board_ui_shared::{
    Icon,
    controls::{Button, Chip, Choice, Dropdown, IconButton, hinted},
    style::{column, note, row},
    theme,
};
use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Styled, div, px};

const PLACE_WIDTH: f32 = 260.0;

/// What the rules are called.
pub(crate) fn title() -> String {
    t("player.auto_rules")
}

/// What `rule` still needs before it enters anyone, in words.
pub(crate) fn asks_for(rule: &AutoEntryRule) -> Option<String> {
    (!rule.ready()).then(|| t("player.auto_pick"))
}

/// The short names of the weekdays, Monday first.
pub(crate) fn weekday_names() -> Vec<String> {
    let names = t("date.weekdays_short");
    names.split(',').map(str::to_owned).collect()
}

/// The name of a part of the rule `id`: `rule-3-kind-store-tournament`.
fn rule_part(id: i64, name: &str) -> String {
    format!("rule-{id}-{}", name.to_lowercase().replace(' ', "-"))
}

impl PlayersTab {
    /// The player's rules, in their order.
    pub(crate) fn rules_of(&self, player_id: i64) -> impl Iterator<Item = &AutoEntryRule> {
        let rules = self.rules.iter();
        rules.filter(move |rule| rule.player_id == player_id)
    }

    /// The places a rule can look in, with their words.
    pub(crate) fn places(&self) -> Vec<(RulePlace, String)> {
        let radius = self.services.settings.current().stores.alert_radius_km;
        rule_places(&self.stores, radius)
    }

    pub(super) fn rules_section(&self, shown: &Card, cx: &Context<Self>) -> Div {
        let id = shown.id;
        let name = div().font_weight(FontWeight::SEMIBOLD).child(title());
        let add = Button::new(part(id, "add_rule"), t("player.auto_add_rule"))
            .quiet()
            .icon(Icon::Add)
            .enabled(!self.rules_busy.contains(&RuleWork::Adding(id)))
            .on_click(cx.listener(move |tab, _, _, cx| tab.add_rule(id, cx)));
        let lines = self
            .rules_of(id)
            .filter_map(|rule| self.rule_line(rule, cx));
        column()
            .gap(px(8.0))
            .child(name)
            .children(lines)
            .child(row().child(add))
    }

    fn rule_line(&self, rule: &AutoEntryRule, cx: &Context<Self>) -> Option<Div> {
        let id = rule.id?;
        let free = !self.rules_busy.contains(&RuleWork::Changing(id));
        let delete = IconButton::new(
            rule_part(id, "delete"),
            Icon::Close,
            t("player.auto_delete_rule"),
        )
        .enabled(free)
        .on_click(cx.listener(move |tab, _, _, cx| tab.delete_rule(id, cx)));
        let place = self.place((id, rule), cx).enabled(free);
        let chips = |chips: Vec<AnyElement>| row().flex_wrap().gap(px(6.0)).children(chips);
        let asks = asks_for(rule).map(|asks| note(asks, cx));
        Some(
            column()
                .gap(px(6.0))
                .pl(px(10.0))
                .border_l_2()
                .border_color(theme::active(cx).outline)
                .child(row().gap(px(6.0)).child(place).child(delete))
                .child(chips(Self::days((id, rule), free.into(), cx)))
                .child(chips(Self::kinds((id, rule), free.into(), cx)))
                .children(asks),
        )
    }

    fn place(&self, (id, rule): (i64, &AutoEntryRule), cx: &Context<Self>) -> Dropdown {
        let places = self.places().into_iter();
        let choices = places.map(|(place, words)| Choice::new(place.key(), words));
        let changed = rule.clone();
        Dropdown::new(
            rule_part(id, "place"),
            choices.collect(),
            place_of(rule).key(),
        )
        .width(PLACE_WIDTH)
        .on_pick(cx.listener(move |tab, key: &str, _, cx| {
            if let Some(place) = RulePlace::parse(key) {
                tab.save_rule(with_place(&changed, place), cx);
            }
        }))
    }

    fn days(
        (id, rule): (i64, &AutoEntryRule),
        free: bounty_board_ui_shared::controls::Availability,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let names = (0u8..).zip(weekday_names());
        let chips = names.map(|(day, name)| {
            let changed = with_day(rule, day);
            Chip::new(rule_part(id, &format!("day-{day}")), name)
                .picked(rule.weekdays.contains(&day))
                .enabled(free)
                .on_click(cx.listener(move |tab, _, _, cx| tab.save_rule(changed.clone(), cx)))
                .into_any_element()
        });
        chips.collect()
    }

    fn kinds(
        (id, rule): (i64, &AutoEntryRule),
        free: bounty_board_ui_shared::controls::Availability,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let chips = ALL_STORE_EVENT_KINDS.map(|kind| {
            let changed = with_kind(rule, kind);
            let name = rule_part(id, &format!("kind-{kind}"));
            let chip = Chip::new(name.clone(), label("store_kind", kind))
                .picked(rule.kinds.contains(kind))
                .enabled(free)
                .on_click(cx.listener(move |tab, _, _, cx| tab.save_rule(changed.clone(), cx)));
            if kind == OTHER_KIND {
                let chip = div().child(chip);
                let hint = t("player.auto_other_tip");
                return hinted(format!("{name}-hint"), chip, hint).into_any_element();
            }
            chip.into_any_element()
        });
        chips.into()
    }
}
