/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:18.465999
+ Revised: 	2026/12/15 20:24:18.465999
*/

//! Who gets which alerts, at which address: their own events only, shared and main addresses, side by side.

use super::{addresses, chat, email, labels, second_tournament, store_reminder};
use crate::Timing;
use crate::notify::Batching;
use crate::store_alerts::AutoEntryOutcome;
use crate::tests::meeting::Meeting;
use crate::tests::world::{Contacts, World, about_regional, id};
use crate::text::AlertText;
use bounty_board_settings::Switch;
use bounty_board_stores::testing::store_event;
use std::collections::BTreeSet;

#[test]
fn test_a_player_going_gets_its_alert_by_email_and_telegram() {
    let world = World::new();
    let tournament = world.tournament();
    let ana = world.player(&Contacts {
        chat: "77",
        ..email("ana@x.test")
    });
    world.going(tournament, &ana);
    let result = world
        .dispatcher
        .dispatch(vec![about_regional(tournament)])
        .unwrap();
    assert_eq!(addresses(&world.player_email.sent_to()), ["ana@x.test"]);
    assert_eq!(addresses(&world.player_telegram.sent_to()), ["77"]);
    let ana = id(&ana);
    let wanted = BTreeSet::from([format!("email → #{ana}"), format!("telegram → #{ana}")]);
    assert!(wanted.is_subset(&labels(&result)));
    let record = &world.notifications()[0];
    assert!(
        record
            .deliveries
            .iter()
            .any(|d| d.channel == format!("email → #{ana}"))
    );
}

#[test]
fn test_another_alert_email_replaces_the_players_own() {
    let world = World::new();
    let tournament = world.tournament();
    let ana = world.player(&Contacts {
        alert_email: "parent@x.test",
        ..email("ana@x.test")
    });
    world.going(tournament, &ana);
    world
        .dispatcher
        .dispatch(vec![about_regional(tournament)])
        .unwrap();
    assert_eq!(addresses(&world.player_email.sent_to()), ["parent@x.test"]);
}

#[test]
fn test_only_their_own_events_and_only_players_who_asked() {
    let world = World::new();
    let tournament = world.tournament();
    let going = world.player(&email("ana@x.test"));
    world.player(&email("bo@x.test")); // not going
    let quiet = world.player(&Contacts {
        email: "cy@x.test",
        ..Contacts::default()
    }); // going, but email alerts off
    world.going(tournament, &going);
    world.going(tournament, &quiet);
    let batch = vec![about_regional(tournament), AlertText::shared().test()];
    world.dispatcher.dispatch(batch).unwrap();
    let sent = world.player_email.sent_to();
    let [(address, message)] = sent.as_slice() else {
        panic!("{sent:?}")
    };
    assert_eq!(address, "ana@x.test");
    assert_eq!(message.headlines, ["SOON: Regional"]); // the test alert is nobody's
    assert_eq!(world.notifier.sent().last().unwrap().headlines.len(), 2); // the main channel gets everything
}

#[test]
fn test_a_store_event_goes_to_the_players_entered_in_it() {
    let world = World::new();
    let ana = world.player(&chat("77"));
    world.entries.enter(id(&ana), &[5]);
    world
        .dispatcher
        .dispatch(vec![store_reminder(5), store_reminder(6)])
        .unwrap();
    let sent = world.player_telegram.sent_to();
    let [(address, message)] = sent.as_slice() else {
        panic!("{sent:?}")
    };
    assert_eq!((address.as_str(), message.headlines.len()), ("77", 1));
}

#[test]
fn test_players_sharing_a_chat_get_one_message_with_both_their_events() {
    let world = World::new();
    let tournament = world.tournament();
    let other = second_tournament(&world);
    let (ana, bo) = (world.player(&chat("77")), world.player(&chat(" 77 ")));
    world.going(tournament, &ana);
    world.going(other, &bo);
    world.going(other, &ana); // both going to this one: still said once
    let batch = vec![about_regional(tournament), about_regional(other)];
    let result = world.dispatcher.dispatch(batch).unwrap();
    let sent = world.player_telegram.sent_to();
    let [(address, message)] = sent.as_slice() else {
        panic!("{sent:?}")
    };
    assert_eq!((address.as_str(), message.headlines.len()), ("77", 2));
    let telegram: Vec<&str> = result
        .deliveries
        .iter()
        .map(|d| d.channel.as_str())
        .filter(|c| c.starts_with("telegram"))
        .collect();
    assert_eq!(
        telegram,
        [format!("telegram → #{}, #{}", id(&ana), id(&bo))]
    );
}

#[test]
fn test_a_shared_chat_on_a_per_alert_channel_gets_each_alert_once_on_its_own() {
    let world = World::new();
    let tournament = world.tournament();
    let other = second_tournament(&world);
    let (ana, bo) = (world.player(&chat("77")), world.player(&chat("77")));
    world.going(tournament, &ana);
    world.going(other, &ana);
    world.going(other, &bo);
    world.player_telegram.set_per_alert(Batching::PerAlert);
    let batch = vec![about_regional(tournament), about_regional(other)];
    let result = world.dispatcher.dispatch(batch).unwrap();
    let each: Vec<(String, usize)> = world
        .player_telegram
        .sent_to()
        .into_iter()
        .map(|(address, m)| (address, m.headlines.len()))
        .collect();
    assert_eq!(each, [("77".to_owned(), 1), ("77".to_owned(), 1)]);
    let telegram: Vec<&str> = result
        .deliveries
        .iter()
        .map(|d| d.channel.as_str())
        .filter(|c| c.starts_with("telegram"))
        .collect();
    let label = format!("telegram → #{}, #{}", id(&ana), id(&bo));
    assert_eq!(telegram, [label.clone(), label]);
}

#[test]
fn test_an_address_that_is_the_main_one_gets_nothing_more() {
    let world = World::new();
    let tournament = world.tournament();
    let ana = world.player(&Contacts {
        chat: "42",
        ..email("Me@X.test")
    });
    world.going(tournament, &ana);
    world.player_email.set_main("me@x.test");
    world.player_telegram.set_main("42");
    world
        .dispatcher
        .dispatch(vec![about_regional(tournament)])
        .unwrap();
    assert!(world.player_email.sent_to().is_empty() && world.player_telegram.sent_to().is_empty());
}

#[test]
fn test_the_main_address_counts_only_while_its_channel_is_on() {
    let world = World::new();
    let tournament = world.tournament();
    let ana = world.player(&chat("42"));
    world.going(tournament, &ana);
    world.player_telegram.set_main("42");
    world.player_telegram.set_enabled(Switch::Off);
    world
        .dispatcher
        .dispatch(vec![about_regional(tournament)])
        .unwrap();
    assert_eq!(addresses(&world.player_telegram.sent_to()), ["42"]);
}

#[test]
fn test_a_kept_chat_with_telegram_switched_off_gets_nothing() {
    let world = World::new();
    let tournament = world.tournament();
    let ana = world.player(&chat("77"));
    world
        .players
        .set_switch(id(&ana), "telegram_alerts", Switch::Off)
        .unwrap();
    world.going(tournament, &ana);
    world
        .dispatcher
        .dispatch(vec![about_regional(tournament)])
        .unwrap();
    assert!(world.player_telegram.sent_to().is_empty());
}

#[test]
fn test_players_addresses_are_sent_to_side_by_side() {
    let world = World::new();
    let tournament = world.tournament();
    let (ana, bo) = (
        world.player(&email("ana@x.test")),
        world.player(&email("bo@x.test")),
    );
    for player in [&ana, &bo] {
        world.going(tournament, player);
    }
    let meeting = Meeting::new(2); // one address after the other would never meet
    world.player_email.on_send(meeting.hook());
    let result = world
        .dispatcher
        .dispatch(vec![about_regional(tournament)])
        .unwrap();
    let mut sent = addresses(&world.player_email.sent_to());
    sent.sort();
    assert_eq!(sent, ["ana@x.test", "bo@x.test"]);
    assert!(
        result.deliveries.iter().all(|d| d.ok),
        "{:?}",
        result.deliveries
    );
}

#[test]
fn test_an_automatic_entry_result_reaches_only_the_players_it_names() {
    let world = World::new();
    let named = world.player(&chat("77"));
    world.player(&chat("88")); // not armed for it
    let lines = ["Alba: entered.".to_owned()];
    let outcome = AutoEntryOutcome {
        lines: &lines,
        player_ids: &[id(&named)],
        timing: Timing::OnTime,
    };
    let alert = AlertText::shared().auto_entry(&store_event(5), &outcome);
    world.dispatcher.dispatch(vec![alert]).unwrap();
    let sent = world.player_telegram.sent_to();
    let [(address, message)] = sent.as_slice() else {
        panic!("{sent:?}")
    };
    assert_eq!(address, "77");
    assert!(
        message.headlines[0].contains("AUTO-ENTRY"),
        "{:?}",
        message.headlines
    );
}
