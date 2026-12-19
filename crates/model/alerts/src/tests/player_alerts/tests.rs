/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:18.591348
+ Revised: 	2026/12/15 20:24:18.591348
*/

//! A test sent to one player's own contacts.

use super::{addresses, chat, email, labels, with_only};
use crate::dispatch::{DispatchError, Outgoing, PlayerDelivery};
use crate::tests::world::{Contacts, World, id};
use crate::text::AlertText;
use crate::{Alert, compose};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::testing::EVENTS_URL;
use bounty_board_settings::SettingsRepository;
use std::collections::BTreeSet;

#[test]
fn test_a_test_reaches_every_contact_of_that_player_only() {
    let world = World::new();
    let ana = world.player(&Contacts {
        chat: "42",
        ..email("ana@x.test")
    });
    world.player(&chat("77"));
    world.player_telegram.set_main("42"); // the main chat too: a test checks the player's own address
    let (result, logged) = logs_at(tracing::Level::INFO, || {
        world.dispatcher.test_player(id(&ana))
    });
    let result = result.unwrap();
    assert!(
        logged.contains(&format!("test sent to player {} on 2 channel(s)", id(&ana))),
        "{logged}"
    );
    assert_eq!(addresses(&world.player_email.sent_to()), ["ana@x.test"]);
    assert_eq!(addresses(&world.player_telegram.sent_to()), ["42"]);
    assert!(world.notifier.sent().is_empty()); // not your channels
    let records: Vec<_> = world
        .notifications()
        .into_iter()
        .filter(|n| n.kind == "test")
        .collect();
    let [record] = records.as_slice() else {
        panic!("{records:?}")
    };
    let logged: BTreeSet<String> = record
        .deliveries
        .iter()
        .map(|d| d.channel.clone())
        .collect();
    assert_eq!(logged, labels(&result));
}

#[test]
fn test_a_test_to_a_player_with_nowhere_to_send_sends_nothing() {
    let world = World::new();
    let ana = world.player(&Contacts {
        email: "ana@x.test",
        ..Contacts::default()
    }); // email switched off
    assert!(
        world
            .dispatcher
            .test_player(id(&ana))
            .unwrap()
            .deliveries
            .is_empty()
    );
    assert_eq!(
        world.dispatcher.test_player(9999),
        Err(DispatchError::UnknownPlayer(9999))
    );
}

#[test]
fn regression_a_test_to_an_unknown_player_leaves_nothing_in_the_log() {
    // The test alert was logged before the player was looked up: a deleted player left an undelivered test.
    let world = World::new();
    assert_eq!(
        world.dispatcher.test_player(9999),
        Err(DispatchError::UnknownPlayer(9999))
    );
    assert!(world.notifications().is_empty());
}

#[test]
fn test_a_test_skips_a_contact_without_its_channel_and_logs_it() {
    let world = World::new();
    let ana = world.player(&Contacts {
        chat: "77",
        ..email("ana@x.test")
    });
    let email_only = with_only(&world, vec![world.player_email.clone()]);
    let settings = world.settings.current();
    let alerts = [AlertText::shared().test()];
    let compose = |batch: &[Alert]| compose(batch, EVENTS_URL);
    let outgoing = Outgoing {
        alerts: &alerts,
        compose: &compose,
        settings: &settings,
    };
    let (sent, logged) = logs_at(tracing::Level::WARN, || {
        email_only.send_test(id(&ana), &outgoing)
    });
    let channels: Vec<String> = sent
        .unwrap()
        .into_iter()
        .map(|d| d.delivery.channel)
        .collect();
    assert_eq!(channels, [format!("email → #{}", id(&ana))]);
    assert_eq!(addresses(&world.player_email.sent_to()), ["ana@x.test"]);
    assert!(logged.contains("no telegram channel"), "{logged}");
}
