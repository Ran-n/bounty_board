/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:21.874335
+ Revised: 	2026/12/15 20:57:15.304508
*/

//! `tests/domain/test_players.py`: a player's names, phone, contacts and cleaning.

use crate::fields::{ALERT_SWITCHES, EDITABLE_FIELDS};
use crate::player::{Contact, PLAYER_FIELDS, Player, UnsavedPlayer};

fn named(first: &str, last: &str, username: &str) -> Player {
    Player {
        first_name: first.to_owned(),
        last_name: last.to_owned(),
        username: username.to_owned(),
        ..Player::default()
    }
}

fn contact(channel: &'static str, address: &str) -> Contact {
    Contact {
        channel,
        address: address.to_owned(),
    }
}

#[test]
fn test_names() {
    assert_eq!(named("Ana", "Lago", "").display_name(), "Ana Lago");
    assert_eq!(named("Ana", "", "").full_name(), "Ana");
    assert_eq!(Player::default().display_name(), "Unnamed player");
    assert_eq!(Player::default().full_name(), "");
}

#[test]
fn test_display_name_falls_back_to_the_username() {
    assert_eq!(named("", "", "ana_lago").display_name(), "ana_lago");
    assert_eq!(named("Ana", "", "ana_lago").display_name(), "Ana");
}

#[test]
fn test_stored_id_is_the_id_once_saved_and_refuses_an_unsaved_player() {
    let saved = Player {
        id: Some(7),
        ..Player::default()
    };
    assert_eq!(saved.stored_id(), Ok(7));
    let error = named("Ana", "", "").stored_id().unwrap_err();
    assert_eq!(error, UnsavedPlayer("Ana".to_owned()));
    assert!(error.to_string().contains("no stored id"));
}

#[test]
fn test_cleaned_strips_every_text_field_and_keeps_the_id() {
    let player = Player {
        id: Some(3),
        first_name: "  Ana ".to_owned(),
        email: " a@b.example\t".to_owned(),
        ..Player::default()
    };
    let expected = Player {
        id: Some(3),
        first_name: "Ana".to_owned(),
        email: "a@b.example".to_owned(),
        ..Player::default()
    };
    assert_eq!(player.cleaned(), expected);
}

fn phone(country: &str, number: &str) -> Player {
    Player {
        phone_country: country.to_owned(),
        phone: number.to_owned(),
        ..Player::default()
    }
}

#[test]
fn test_phone_country_code_and_full_phone_come_from_the_country() {
    assert_eq!(phone("ES", "600 000 000").phone_country_code(), "+34");
    assert_eq!(phone("ES", "600 000 000").full_phone(), "+34 600 000 000");
    assert_eq!(phone("CA", "").phone_country_code(), "+1");
    assert_eq!(phone("", "600").full_phone(), "600");
    assert_eq!(phone("", "600").phone_country_code(), "");
    assert_eq!(phone("ES", "").full_phone(), "");
}

#[test]
fn test_handle_is_the_username_else_the_name() {
    let cases = [
        (named("Ana", "Lago", "ana_lago"), "ana_lago"),
        (named("Ana", "Lago", ""), "Ana Lago"),
        (Player::default(), "Unnamed player"),
    ];
    for (player, handle) in cases {
        assert_eq!(player.handle(), handle);
    }
}

#[test]
fn test_cleaned_leaves_the_switches_alone() {
    let player = Player {
        email_alerts: true,
        alert_email: " a@b.example ".to_owned(),
        ..Player::default()
    }
    .cleaned();
    assert!(player.email_alerts);
    assert_eq!(player.alert_email, "a@b.example");
}

/// A player's two alert switches.
#[derive(Clone, Copy)]
struct Alerting {
    email: bool,
    telegram: bool,
}

const NO_ALERTS: Alerting = Alerting {
    email: false,
    telegram: false,
};
const EMAIL_ALERTS: Alerting = Alerting {
    email: true,
    telegram: false,
};
const TELEGRAM_ALERTS: Alerting = Alerting {
    email: false,
    telegram: true,
};
const BOTH_ALERTS: Alerting = Alerting {
    email: true,
    telegram: true,
};

fn with_contacts(email: &str, alert_email: &str, chat: &str, switches: Alerting) -> Player {
    Player {
        email: email.to_owned(),
        alert_email: alert_email.to_owned(),
        telegram_chat_id: chat.to_owned(),
        email_alerts: switches.email,
        telegram_alerts: switches.telegram,
        ..Player::default()
    }
}

#[test]
fn test_contacts_reuse_the_email_unless_another_is_given() {
    let cases = [
        // an email alone doesn't send alerts
        (with_contacts("a@b.example", "", "", NO_ALERTS), vec![]),
        (
            with_contacts("a@b.example", "", "", EMAIL_ALERTS),
            vec![contact("email", "a@b.example")],
        ),
        (
            with_contacts("a@b.example", "c@d.example", "", EMAIL_ALERTS),
            vec![contact("email", "c@d.example")],
        ),
        // nowhere to send
        (with_contacts("", "", "", EMAIL_ALERTS), vec![]),
        (
            with_contacts("", "", "77", TELEGRAM_ALERTS),
            vec![contact("telegram", "77")],
        ),
        // kept, but switched off
        (with_contacts("", "", "77", NO_ALERTS), vec![]),
    ];
    for (player, contacts) in cases {
        assert_eq!(player.contacts(), contacts, "{player:?}");
    }
}

#[test]
fn unit_contacts_list_email_before_telegram() {
    let player = with_contacts("a@b.example", "", "77", BOTH_ALERTS);
    assert_eq!(
        player.contacts(),
        [contact("email", "a@b.example"), contact("telegram", "77")]
    );
}

#[test]
fn test_cleaned_upper_cases_the_phone_country() {
    assert_eq!(phone(" es ", "").cleaned().phone_country, "ES");
}

#[test]
fn test_every_copyable_field_exists_on_player() {
    let player = Player::default();
    for name in PLAYER_FIELDS {
        assert!(
            player.text_field(name).is_some() || name == "phone_country_code",
            "{name}"
        );
    }
}

#[test]
fn test_editable_fields_are_the_saved_text_fields() {
    assert!(EDITABLE_FIELDS.contains(&"phone_country"));
    assert!(EDITABLE_FIELDS.contains(&"alert_email"));
    for name in ["id", "phone_country_code"]
        .into_iter()
        .chain(ALERT_SWITCHES)
    {
        assert!(!EDITABLE_FIELDS.contains(&name), "{name}");
    }
    let mut player = Player::default();
    for name in EDITABLE_FIELDS {
        player
            .text_field_mut(name)
            .map(|field| name.clone_into(field))
            .unwrap();
        assert_eq!(player.text_field(name), Some(name));
    }
    assert!(player.text_field_mut("id").is_none() && player.text_field("nope").is_none());
}

#[test]
fn unit_switches_are_found_by_name() {
    let mut player = Player::default();
    for name in ALERT_SWITCHES {
        *player.switch_mut(name).unwrap() = true;
    }
    assert!(player.email_alerts && player.telegram_alerts);
    assert!(player.switch_mut("email").is_none());
}

#[test]
fn unit_a_field_label_is_in_the_translators_language() {
    let english = bounty_board_i18n::shared();
    assert_eq!(
        crate::player::player_field_label(english, "email"),
        english.t("player.field.email", &[])
    );
    assert_ne!(
        crate::player::player_field_label(english, "email"),
        "player.field.email"
    );
}
