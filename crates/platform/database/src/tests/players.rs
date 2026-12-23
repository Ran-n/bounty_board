/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.891934
+ Revised: 	2026/12/16 04:46:16.891934
*/

//! Players and who is going where.

use super::{Scratch, assert_integrity, committed, failing, ok, seed};
use bounty_board_core::events::Regional;
use bounty_board_core::store::StoreError;
use bounty_board_core::testing::regional;
use bounty_board_players::player::Player;
use bounty_board_players::ports::{Attendance, Going, Players};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn named(first_name: &str) -> Player {
    Player {
        first_name: first_name.to_owned(),
        ..Player::default()
    }
}

#[test]
fn test_players_add_update_list_delete() {
    let scratch = Scratch::new();
    let (ana, bo) = committed(&scratch, |work| {
        let ana = Player {
            email: "a@b.example".to_owned(),
            ..named("Ana")
        };
        (
            ok(work.players().save(&ana)),
            ok(work.players().save(&named("Bo"))),
        )
    });
    assert!(ana.id.is_some() && bo.id != ana.id);
    committed(&scratch, |work| {
        let renamed = Player {
            id: ana.id,
            last_name: "Lago".to_owned(),
            email: "a@b.example".to_owned(),
            ..named("Ana")
        };
        ok(work.players().save(&renamed));
    });
    committed(&scratch, |work| {
        let names: Vec<String> = ok(work.players().all())
            .iter()
            .map(Player::full_name)
            .collect();
        assert_eq!(names, vec!["Ana Lago", "Bo"]);
        ok(work.players().delete(bo.id.unwrap_or_default()));
        ok(work.players().delete(9999)); // already gone: nothing to do
    });
    let ids: Vec<Option<i64>> = ok(scratch.work().players().all())
        .iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(ids, vec![ana.id]);
}

#[test]
fn test_player_round_trips_every_field() {
    let scratch = Scratch::new();
    let player = Player {
        id: None,
        first_name: "Ana".to_owned(),
        last_name: "Lago".to_owned(),
        bandai_id: "0123".to_owned(),
        username: "ana_lago".to_owned(),
        email: "a@b.example".to_owned(),
        phone_country: "ES".to_owned(),
        phone: "600 000 000".to_owned(),
        country: "Spain".to_owned(),
        birth_date: "2001-04-23".to_owned(),
        email_alerts: true,
        alert_email: "ana@c.example".to_owned(),
        telegram_chat_id: "77".to_owned(),
        telegram_alerts: true,
    };
    let saved = committed(&scratch, |work| ok(work.players().save(&player)));
    let expected = Player {
        id: saved.id,
        ..player
    };
    assert_eq!(ok(scratch.work().players().all()), vec![expected]);
}

#[test]
fn unit_updating_a_player_gone_meanwhile_is_missing() {
    let scratch = Scratch::new();
    let gone = Player {
        id: Some(404),
        ..named("Gone")
    };
    let error = failing(&scratch, |work| work.players().save(&gone));
    assert_eq!(error, StoreError::Missing("player 404".to_owned()));
}

#[test]
fn test_attendance_marks_unmarks_and_lists() {
    let scratch = Scratch::new();
    let b = Regional {
        organizer: "B".to_owned(),
        ..regional()
    };
    let [first, second] = seed(&scratch, &[regional(), b])[..] else {
        panic!("two tournaments")
    };
    let (ana, bo) = committed(&scratch, |work| {
        let ana = ok(work.players().save(&named("Ana")))
            .id
            .unwrap_or_default();
        let bo = ok(work.players().save(&named("Bo"))).id.unwrap_or_default();
        let going = work.attendance();
        assert_eq!(ok(going.all()), BTreeMap::new());
        ok(going.set(first, ana, Going::Yes));
        ok(going.set(first, ana, Going::Yes)); // already going: still one mark
        ok(going.set(first, bo, Going::Yes));
        ok(going.set(second, bo, Going::Yes));
        ok(going.set(second, ana, Going::No)); // wasn't going: nothing to do
        (ana, bo)
    });
    committed(&scratch, |work| {
        let expected = BTreeMap::from([
            (first, BTreeSet::from([ana, bo])),
            (second, BTreeSet::from([bo])),
        ]);
        assert_eq!(ok(work.attendance().all()), expected);
        ok(work.attendance().set(second, bo, Going::No));
    });
    let expected = BTreeMap::from([(first, BTreeSet::from([ana, bo]))]);
    assert_eq!(ok(scratch.work().attendance().all()), expected);
}

#[test]
fn test_deleting_a_player_drops_their_attendance() {
    let scratch = Scratch::new();
    let [rid] = seed(&scratch, &[regional()])[..] else {
        panic!("one tournament")
    };
    let (ana, bo) = committed(&scratch, |work| {
        let ana = ok(work.players().save(&named("Ana")))
            .id
            .unwrap_or_default();
        let bo = ok(work.players().save(&named("Bo"))).id.unwrap_or_default();
        ok(work.attendance().set(rid, ana, Going::Yes));
        ok(work.attendance().set(rid, bo, Going::Yes));
        (ana, bo)
    });
    committed(&scratch, |work| ok(work.players().delete(ana)));
    let expected = BTreeMap::from([(rid, BTreeSet::from([bo]))]);
    assert_eq!(ok(scratch.work().attendance().all()), expected);
}

#[test]
fn test_attendance_needs_a_real_tournament_and_player() {
    let scratch = Scratch::new();
    let error = failing(&scratch, |work| work.attendance().set(404, 404, Going::Yes));
    assert_integrity(&error);
}
