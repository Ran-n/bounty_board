/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:56:39.629567
+ Revised: 	2026/12/20 01:56:39.629567
*/

//! Where a player's alert went, in words: the ported `tests/ui/test_delivery_labels.py` and the channel cases of
//! `test_remembered_open_state.py` and `test_save_failures_and_log_privacy.py`. The log keeps player IDs only.

use crate::delivery_words::{
    PlayerNames, channel_label, channel_label_in, player_names, test_result, test_result_in,
};
use crate::dispatch::DispatchResult;
use crate::log::Delivery;
use crate::player_alerts::{DELIVERY_ARROW, RECIPIENT_SEPARATOR};
use bounty_board_i18n::{LANGUAGES, Translator};
use bounty_board_players::Player;

fn names(named: &[(i64, &str)]) -> PlayerNames {
    named
        .iter()
        .map(|(id, name)| (*id, (*name).to_owned()))
        .collect()
}

fn english(channel: &str, named: &[(i64, &str)]) -> String {
    channel_label_in(&Translator::bundled(), channel, &names(named))
}

fn sent(deliveries: Vec<Delivery>) -> DispatchResult {
    DispatchResult {
        notification_ids: Vec::new(),
        deliveries,
    }
}

#[test]
fn test_player_ids_become_the_players_names() {
    assert_eq!(english("email → #3", &[(3, "ana")]), "Email → ana");
}

#[test]
fn test_several_ids_become_several_names() {
    let label = english("telegram → #3, #4", &[(3, "ana"), (4, "ran")]);
    assert_eq!(label, "Telegram → ana, ran");
}

#[test]
fn test_a_deleted_player_reads_as_player_number() {
    assert_eq!(
        english("email → #3, #9", &[(3, "ana")]),
        "Email → ana, player #9"
    );
}

#[test]
fn test_without_any_names_every_id_reads_as_player_number() {
    assert_eq!(english("email → #3", &[]), "Email → player #3");
}

#[test]
fn test_an_old_label_keeps_the_name_it_was_saved_with() {
    assert_eq!(
        english("email → ana #3", &[(3, "someone else")]),
        "Email → ana #3"
    );
    assert_eq!(english("email → ana #3", &[]), "Email → ana #3");
}

#[test]
fn test_plain_channels_are_unchanged() {
    assert_eq!(english("toast", &[(1, "x")]), "Desktop");
    assert_eq!(english("carrier pigeon", &[]), "carrier pigeon");
}

#[test]
fn test_a_player_with_no_name_reads_as_player_number() {
    assert_eq!(english("email → #3", &[(3, "")]), "Email → player #3");
}

#[test]
fn test_player_names_use_the_handle() {
    let player = |id, username: &str| Player {
        id,
        username: username.to_owned(),
        ..Player::default()
    };
    let players = [player(Some(7), "ana"), player(None, "unsaved")];
    assert_eq!(player_names(&players), names(&[(7, "ana")]));
}

#[test]
fn test_a_test_send_names_the_players() {
    let result = sent(vec![Delivery::sent("email → #3, #4")]);
    let told = test_result(&result, "nowhere", &names(&[(3, "ana"), (4, "ran")]));
    assert!(told.is_ok_and(|text| text.contains("Email → ana, ran")));
}

#[test]
fn test_a_failed_test_send_names_the_players() {
    let result = sent(vec![Delivery::failed("telegram → #3", "timed out")]);
    let told = test_result(&result, "nowhere", &names(&[(3, "ana")]));
    assert!(told.is_err_and(|text| text.contains("Telegram → ana: timed out")));
}

#[test]
fn unit_a_test_with_no_channel_on_says_so() {
    let told = test_result(&sent(Vec::new()), "nowhere", &PlayerNames::new());
    assert_eq!(told, Err("nowhere".to_owned()));
}

#[test]
fn regression_every_language_names_the_delivery_channels() {
    let translator = Translator::bundled();
    for (language, _) in LANGUAGES {
        let catalog = translator.keys(language);
        for channel in ["toast", "email", "telegram", "players"] {
            let key = format!("channel.{channel}");
            assert!(catalog.contains_key(&key), "{language} {key}");
        }
        let named = catalog.keys().filter(|key| key.starts_with("channel."));
        assert_eq!(named.count(), 4, "{language}");
        translator.choose(language);
        assert!(
            !translator.label("channel", "toast").is_empty(),
            "{language}"
        );
    }
}

#[test]
fn test_channel_label_translates_the_channel_and_keeps_where_it_went() {
    let cases = [
        ("email", "Email"),
        ("toast", "Desktop"),
        ("email → ana #3", "Email → ana #3"),
        ("carrier pigeon", "carrier pigeon"),
    ];
    for (channel, label) in cases {
        assert_eq!(channel_label(channel, &PlayerNames::new()), label);
    }
}

#[test]
fn regression_a_test_result_names_the_channels_in_words() {
    let result = sent(vec![
        Delivery::sent("toast"),
        Delivery::failed("telegram", "timed out"),
    ]);
    let told = test_result_in(
        &Translator::bundled(),
        &result,
        "nowhere",
        &PlayerNames::new(),
    );
    assert_eq!(
        told,
        Err("Some channels failed. Telegram: timed out".to_owned())
    );
}

#[test]
fn test_the_delivery_constants_are_the_applications() {
    // What the dispatcher writes between the channel and its players is what the label takes apart.
    let written = format!("email{DELIVERY_ARROW}#3{RECIPIENT_SEPARATOR}#4");
    assert_eq!(written, "email → #3, #4");
    assert_eq!(english(&written, &[(3, "a"), (4, "b")]), "Email → a, b");
}
