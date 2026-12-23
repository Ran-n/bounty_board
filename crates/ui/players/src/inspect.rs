/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:34.600645
+ Revised: 	2026/12/20 15:43:35.596654
*/

//! What the tab says of itself to the UI tests: what a person would read on each card, and what is under way.

use crate::{
    card::{Card, Test},
    rules::{RuleWork, place_of},
    tab::PlayersTab,
    view::{
        account::pill_text,
        alerts::{CHANNELS, missing_text, offers_test, switch_label},
        details::{hint_of, label_of},
        header::{Corner, question},
        rules::{asks_for, title, weekday_names},
    },
};
use bounty_board_entries::AutoEntryRule;
use bounty_board_events::phone_countries::{country_named, phone_country};
use bounty_board_players::FIELD_ROWS;
use bounty_board_ui_shared::driver::Inspect;
use gpui::{App, Window};
use serde_json::{Map, Value, json};

impl Inspect for PlayersTab {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let cards = self.cards.iter();
        let cards: Vec<Value> = cards.map(|card| self.said_of(card, window, cx)).collect();
        json!({
            "loaded": self.loaded, "adding": self.adding, "nothing": self.nothing(), "cards": cards,
        })
    }
}

impl PlayersTab {
    fn said_of(&self, card: &Card, window: &Window, cx: &App) -> Value {
        let player = &card.player;
        let names = FIELD_ROWS.into_iter().flatten();
        let fields: Map<String, Value> = names
            .filter_map(|name| Some((name.to_owned(), field(card, name, window, cx)?)))
            .collect();
        let rules: Vec<Value> = self.rules_of(card.id).map(|rule| self.rule(rule)).collect();
        let phone = phone_country(card.phone_country_code());
        let country = card.field("country");
        let country =
            country.and_then(|field| country_named(field.read(cx).input().read(cx).text()));
        json!({
            "id": card.id, "initials": player.initials(), "title": player.display_name(),
            "subline": player.identity_line(), "account": self.account_of(card, window, cx), "fields": fields,
            "phone_country": phone.map(|country| country.code), "dial_code": phone.map(|country| country.dial_code()),
            "phone_country_problem": card.phone_country.problem.as_ref().map(bounty_board_ui_shared::fields::Wording::text),
            "country": country.map(|country| country.code), "alerts": alerts_of(card, window, cx), "rules_title": title(), "rules": rules,
        })
    }

    fn account_of(&self, card: &Card, window: &Window, cx: &App) -> Value {
        let corner = self.corner(card);
        let state = match corner {
            Corner::Asking(asked) if asked.deleting => "deleting",
            Corner::Asking(_) => "asking",
            Corner::SignedIn(_) => "signed-in",
            Corner::Waiting => "waiting",
            Corner::SignedOut => "signed-out",
        };
        let question = matches!(corner, Corner::Asking(_)).then(|| question(&card.player));
        let token = card.account.token.as_ref().map(|token| {
            let input = token.input.read(cx);
            json!({
                "text": input.text(), "shown": input.shown(), "checking": token.checking,
                "focused": input.is_focused(window), "problem": self.token_problem(card),
            })
        });
        json!({
            "state": state, "pill": pill_text(&corner), "question": question, "can_sign_in": self.sign_in.waiting.is_none(),
            "closing": self.sign_in.closing, "signing_out": card.account.signing_out,
            "problem": self.sign_in_problem(card), "token": token,
        })
    }

    fn rule(&self, rule: &AutoEntryRule) -> Value {
        let busy = rule
            .id
            .is_some_and(|id| self.rules_busy.contains(&RuleWork::Changing(id)));
        let names = (0u8..).zip(weekday_names());
        let days = names.filter(|(day, _)| rule.weekdays.contains(day));
        let days: Vec<String> = days.map(|(_, name)| name).collect();
        let places = self.places().into_iter();
        let places: Vec<Value> = places
            .map(|(place, words)| json!([place.key(), words]))
            .collect();
        json!({
            "id": rule.id, "place": place_of(rule).key(), "places": places, "days": days, "kinds": rule.kinds,
            "asks": asks_for(rule), "busy": busy,
        })
    }
}

/// What the field called `name` shows, and how its last save went.
fn field(card: &Card, name: &str, window: &Window, cx: &App) -> Option<Value> {
    let field = card.field(name)?.read(cx);
    let input = field.input().read(cx);
    Some(json!({
        "label": label_of(name), "hint": hint_of(name), "text": input.text(), "error": field.error(),
        "saved": field.just_saved(), "focused": input.is_focused(window),
    }))
}

fn alerts_of(card: &Card, window: &Window, cx: &App) -> Value {
    let channels = CHANNELS.into_iter().map(|(switch, name)| {
        let on = card.is_on(switch);
        let place = on.then(|| field(card, name, window, cx));
        let saving = card.alerts.switching.contains_key(switch);
        (
            switch.to_owned(),
            json!({"label": switch_label(switch), "on": on, "saving": saving, "field": place}),
        )
    });
    let channels: Map<String, Value> = channels.collect();
    let offered = offers_test(card);
    json!({
        "channels": channels, "offers_test": offered, "missing": missing_text(card).filter(|_| offered),
        "testing": matches!(card.alerts.test, Test::Sending),
        "test_problem": card.alerts.test.problem().filter(|_| offered),
        "detecting": card.alerts.detector.read(cx).is_asking(),
    })
}
