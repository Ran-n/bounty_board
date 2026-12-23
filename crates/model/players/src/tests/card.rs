/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:48:32.236710
+ Revised: 	2026/12/20 15:21:38.415170
*/

//! What a player's card says and offers, with nothing drawn.

use crate::country_search::{CountrySearch, countries};
use crate::rule_places::{RulePlace, rule_places_in};
use crate::{
    ALERT_SWITCHES, CardWidth, EDITABLE_FIELDS, FIELD_ROWS, Player, field_hint, same_email,
};
use bounty_board_i18n::Translator;
use proptest::prelude::*;
use std::collections::BTreeMap;

fn english() -> Translator {
    let translator = Translator::bundled();
    translator.choose("en");
    translator
}

fn named(first_name: &str, last_name: &str, username: &str) -> Player {
    Player {
        first_name: first_name.to_owned(),
        last_name: last_name.to_owned(),
        username: username.to_owned(),
        ..Player::default()
    }
}

#[test]
fn test_initials() {
    for (player, expected) in [
        (named("Alba", "Lago Abad", ""), "AL"),
        (named("alba", "", ""), "A"),
        (named("", "Lago", ""), "L"),
        (named("", "", "·Estrela·"), "E"),
        (named("", "", ""), ""),
    ] {
        assert_eq!(player.initials(), expected);
    }
}

#[test]
fn unit_the_identity_line_says_what_is_filled() {
    let line = |username: &str, bandai_id: &str| {
        let player = Player {
            bandai_id: bandai_id.to_owned(),
            ..named("Alba", "", username)
        };
        player.identity_line_in(&english())
    };
    assert_eq!(
        line("·Estrela·", "0000123456").as_deref(),
        Some("·Estrela· · ID 0000123456")
    );
    assert_eq!(line("ana", "").as_deref(), Some("ana"));
    assert_eq!(line("", "123").as_deref(), Some("ID 123"));
    assert_eq!(line("", ""), None);
    bounty_board_i18n::choose("en");
    assert_eq!(named("", "", "ana").identity_line().as_deref(), Some("ana"));
}

#[test]
fn unit_the_card_has_a_field_for_each_detail_and_room_for_it() {
    let shown: Vec<&str> = FIELD_ROWS.into_iter().flatten().collect();
    assert_eq!(shown.len(), 8);
    assert!(shown.iter().all(|name| EDITABLE_FIELDS.contains(name)));
    let laid_out = |width: f32| {
        let card = CardWidth::in_window(width);
        (card.fields(), card.halves())
    };
    assert_eq!(laid_out(1180.0), (4, true));
    assert_eq!(laid_out(768.0), (4, true));
    assert_eq!(laid_out(767.0), (2, false));
    assert_eq!(laid_out(576.0), (2, false));
    assert_eq!(laid_out(575.0), (1, false));
}

#[test]
fn unit_every_hint_is_in_the_catalog() {
    let translator = english();
    for name in EDITABLE_FIELDS {
        if let Some(key) = field_hint(name) {
            assert_ne!(translator.t(key, &[]), key);
        }
    }
    assert_eq!(field_hint("first_name"), None);
    assert_eq!(field_hint("birth_date"), Some("players.hint.birth_date"));
}

#[test]
fn unit_the_players_own_email_is_not_saved_as_the_address_for_the_alerts() {
    let player = Player {
        email: "ana@z.test".to_owned(),
        ..Player::default()
    };
    assert_eq!(player.alert_email_to_save(" ANA@Z.test "), "");
    assert_eq!(player.alert_email_to_save("parent@x.test"), "parent@x.test");
    assert_eq!(player.alert_email_to_save(""), "");
    assert!(same_email("a@b.test", "A@b.test") && !same_email("", ""));
}

#[test]
fn unit_a_channel_switched_on_with_nowhere_to_send_is_named() {
    let mut player = Player::default();
    assert!(!player.alerts_on() && player.alerts_missing().is_empty());
    player.email_alerts = true;
    player.telegram_alerts = true;
    assert!(player.alerts_on());
    assert_eq!(
        player.alerts_missing(),
        ["players.no_alert_email", "players.no_chat_id"]
    );
    "77".clone_into(&mut player.telegram_chat_id);
    assert_eq!(player.alerts_missing(), ["players.no_alert_email"]);
    "ana@x.test".clone_into(&mut player.email);
    assert!(player.alerts_missing().is_empty());
}

/// Two saves under way may answer the other way round: the older answer put the newer field back.
#[test]
fn unit_only_the_field_that_was_saved_is_adopted() {
    let mut shown = named("Ana", "Lago", "ana");
    let saved = Player {
        email_alerts: true,
        telegram_alerts: true,
        ..named("Eva", "", "eva")
    };
    shown.adopt(&saved, "first_name");
    assert_eq!(shown, named("Eva", "Lago", "ana"));
    for name in ALERT_SWITCHES {
        shown.adopt(&saved, name);
    }
    assert!(shown.email_alerts && shown.telegram_alerts);
    let before = shown.clone();
    shown.adopt(&saved, "shoe_size");
    assert_eq!(shown, before, "no such field");
}

#[test]
fn unit_a_country_is_found_by_name_code_and_dialling_code() {
    let search = CountrySearch::default();
    let found = |query: &str| -> Vec<&str> {
        let codes = countries().iter().map(|country| country.code);
        codes.filter(|code| search.finds(query, code)).collect()
    };
    assert_eq!(found("canad"), ["CA"]);
    assert_eq!(found("+351"), ["PT"]);
    assert_eq!(found("reunion"), ["RE"]);
    assert_eq!(found("nowhere"), [""; 0]);
    assert_eq!(found("").len(), countries().len());
}

#[test]
fn unit_places_start_with_the_favourites_and_the_radius_then_the_stores_a_to_z() {
    let stores = [(30, "hobby Port"), (7, "Dragon Cards"), (9, "Zeppelin")];
    let stores: BTreeMap<i64, String> = stores
        .into_iter()
        .map(|(id, name)| (id, name.to_owned()))
        .collect();
    let places = rule_places_in(&english(), &stores, 10);
    let said: Vec<(String, &str)> = places
        .iter()
        .map(|(place, words)| (place.key(), words.as_str()))
        .collect();
    let expected = [
        ("favourites", "Favourite stores"),
        ("radius", "Within 10 km"),
        ("store:7", "Dragon Cards"),
        ("store:30", "hobby Port"),
        ("store:9", "Zeppelin"),
    ];
    assert_eq!(said, expected.map(|(key, words)| (key.to_owned(), words)));
    assert_eq!(crate::rule_places(&stores, 10).len(), places.len());
    for (place, _) in places {
        assert_eq!(RulePlace::parse(&place.key()), Some(place));
    }
    assert_eq!(RulePlace::parse("store:x"), None);
    assert_eq!(RulePlace::parse("moon"), None);
}

proptest! {
    #[test]
    fn property_initials_are_in_upper_case(first in ".{0,12}", last in ".{0,12}", user in ".{0,12}") {
        let initials = named(&first, &last, &user).initials();
        prop_assert_eq!(initials.to_uppercase(), initials.clone());
    }
}
