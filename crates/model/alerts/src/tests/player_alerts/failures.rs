/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:18.314740
+ Revised: 	2026/12/15 20:31:33.739776
*/

//! A player's delivery that fails, or a bug on the way: recorded on its own, the others kept, nothing personal
//! logged.

use super::{BUG, addresses, chat, email, labels, store_reminder, with_only};
use crate::dispatch::{Outgoing, PlayerDelivery};
use crate::player_alerts::PlayerAlerts;
use crate::tests::world::{World, about_regional, id};
use crate::{Alert, compose};
use bounty_board_core::log_capture::{logs, logs_at};
use bounty_board_core::testing::EVENTS_URL;
use bounty_board_settings::SettingsRepository;
use std::sync::Arc;

#[test]
fn test_a_failed_player_delivery_is_reported_without_the_address() {
    let world = World::new();
    let tournament = world.tournament();
    let ana = world.player(&chat("77"));
    world.going(tournament, &ana);
    world
        .player_telegram
        .fail_with(Some("Forbidden: bot was blocked by the user"));
    let (result, logged) = logs_at(tracing::Level::INFO, || {
        world.dispatcher.dispatch(vec![about_regional(tournament)])
    });
    let result = result.unwrap();
    let failures = result.failures();
    let [failure] = failures.as_slice() else {
        panic!("{failures:?}")
    };
    assert_eq!(failure.channel, format!("telegram → #{}", id(&ana)));
    assert!(failure.error.contains("blocked"));
    assert!(!world.notifier.sent().is_empty()); // the main channel still went out
    // every line, its timestamp left out (its microseconds could read 77)
    let untimed = logged
        .lines()
        .map(|line| line.split_once(' ').map_or(line, |(_, rest)| rest));
    assert!(untimed.clone().all(|line| !line.contains("77")), "{logged}");
    assert!(untimed.count() > 0, "{logged}");
}

#[test]
fn test_a_contact_without_its_channel_is_logged() {
    let world = World::new();
    let tournament = world.tournament();
    let ana = world.player(&chat("77"));
    world.going(tournament, &ana);
    let email_only = with_only(&world, vec![world.player_email.clone()]);
    let settings = world.settings.current();
    let alerts = [about_regional(tournament)];
    let compose = |batch: &[Alert]| compose(batch, EVENTS_URL);
    let outgoing = Outgoing {
        alerts: &alerts,
        compose: &compose,
        settings: &settings,
    };
    let (sent, logged) = logs_at(tracing::Level::WARN, || email_only.send(&outgoing));
    assert!(sent.is_empty());
    assert!(logged.contains("no telegram channel"), "{logged}");
}

#[test]
fn regression_a_players_name_is_never_in_a_delivery_label_or_the_log() {
    // The label was `email → <username> #id`: the name went into the log (shipped as diagnostics) and the
    // stored delivery.
    let world = World::new();
    let tournament = world.tournament();
    let ana = world.player(&email("ana@x.test"));
    world
        .players
        .set_field(id(&ana), "username", "secret_ana")
        .unwrap();
    world.going(tournament, &ana);
    let (result, logged) = logs_at(tracing::Level::INFO, || {
        world.dispatcher.dispatch(vec![about_regional(tournament)])
    });
    let label = format!("email → #{}", id(&ana));
    assert!(labels(&result.unwrap()).contains(&label));
    assert!(
        !logged.contains("secret_ana") && !logged.contains("ana@x.test"),
        "{logged}"
    );
    assert!(
        logged.contains(&format!("{label} delivery sent")),
        "{logged}"
    );
    let stored = world.notifications();
    assert!(
        stored
            .iter()
            .flat_map(|n| &n.deliveries)
            .all(|d| !d.channel.contains("secret_ana"))
    );
}

#[test]
fn regression_a_lookup_failure_is_a_failed_delivery_and_the_main_channels_are_kept() {
    // The players' lookup raised out of `send` (before `deliver`'s own handling), so `dispatch` threw and the
    // main channels' deliveries were never recorded.
    let world = World::new();
    world.player(&chat("77"));
    world.entries.break_with("tcg+ lookup bug");
    let (result, logged) = logs(|| world.dispatcher.dispatch(vec![store_reminder(5)]));
    let result = result.unwrap();
    assert!(world.player_telegram.sent_to().is_empty() && !world.notifier.sent().is_empty());
    let failures = result.failures();
    let [failure] = failures.as_slice() else {
        panic!("{failures:?}")
    };
    assert_eq!(
        (failure.channel.as_str(), failure.error.as_str()),
        ("players", BUG)
    );
    let ours: Vec<&str> = logged
        .lines()
        .filter(|l| l.contains("bounty_board::player_alerts"))
        .collect();
    assert!(
        !ours.is_empty() && ours.iter().all(|l| l.contains("ERROR")),
        "{logged}"
    );
    assert!(logged.contains("tcg+ lookup bug"), "{logged}");
    let record = &world.notifications()[0];
    let saved: Vec<&str> = record
        .deliveries
        .iter()
        .filter(|d| !d.ok)
        .map(|d| d.channel.as_str())
        .collect();
    assert_eq!(saved, ["players"]);
}

#[test]
fn test_a_recipients_bug_is_a_failed_delivery_of_that_address_only() {
    let world = World::new();
    let tournament = world.tournament();
    let (ana, bo) = (
        world.player(&email("ana@x.test")),
        world.player(&chat("77")),
    );
    for player in [&ana, &bo] {
        world.going(tournament, player);
    }
    world
        .player_email
        .on_send(Arc::new(|_, _| panic!("send bug"))); // deliver() records this one itself
    let (result, logged) = logs(|| world.dispatcher.dispatch(vec![about_regional(tournament)]));
    let result = result.unwrap();
    assert_eq!(addresses(&world.player_telegram.sent_to()), ["77"]);
    let failed: Vec<&str> = result
        .failures()
        .iter()
        .map(|d| d.channel.as_str())
        .collect();
    assert_eq!(failed, [format!("email → #{}", id(&ana))]);
    let batches = logged
        .lines()
        .any(|l| l.contains("bounty_board::batches") && l.contains("ERROR"));
    assert!(batches, "{logged}");
}

#[test]
fn test_a_recipient_whose_send_itself_raises_is_a_failed_delivery_and_the_others_are_kept() {
    // The recipient's own sending (outside a message's, which `deliver` handles) fails with a bug: asking the
    // email channel how it batches panics, and only ana is on email.
    let world = World::new();
    let tournament = world.tournament();
    let (ana, bo) = (
        world.player(&email("ana@x.test")),
        world.player(&chat("77")),
    );
    for player in [&ana, &bo] {
        world.going(tournament, player);
    }
    world.player_email.break_batching();
    let (result, logged) = logs(|| world.dispatcher.dispatch(vec![about_regional(tournament)]));
    let result = result.unwrap();
    assert_eq!(addresses(&world.player_telegram.sent_to()), ["77"]);
    let failures = result.failures();
    let [failure] = failures.as_slice() else {
        panic!("{failures:?}")
    };
    assert_eq!(failure.channel, format!("email → #{}", id(&ana)));
    assert_eq!(failure.error, BUG);
    let ours: Vec<&str> = logged
        .lines()
        .filter(|l| l.contains("bounty_board::player_alerts"))
        .collect();
    let [line] = ours.as_slice() else {
        panic!("{logged}")
    };
    assert!(
        line.contains("ERROR") && line.contains("email batching bug"),
        "{logged}"
    );
    assert!(!logged.contains("ana@x.test"), "{logged}");
}

#[test]
fn unit_a_store_that_fails_the_players_lookup_is_a_failed_delivery() {
    let world = World::new();
    world.player(&chat("77"));
    let broken = crate::tests::world::Uow::new(world.uow.state());
    broken.fail_with(Some(bounty_board_core::store::StoreError::Failed(
        "locked".to_owned(),
    )));
    let players = PlayerAlerts::new(
        broken,
        vec![world.player_telegram.clone()],
        world.entries.clone(),
    );
    let settings = world.settings.current();
    let alerts = [store_reminder(5)];
    let compose = |batch: &[Alert]| compose(batch, EVENTS_URL);
    let outgoing = Outgoing {
        alerts: &alerts,
        compose: &compose,
        settings: &settings,
    };
    let (sent, logged) = logs(|| players.send(&outgoing));
    let channels: Vec<(&str, bool)> = sent
        .iter()
        .map(|d| (d.delivery.channel.as_str(), d.delivery.ok))
        .collect();
    assert_eq!(channels, [("players", false)]);
    assert!(logged.contains("locked"), "{logged}");
}
