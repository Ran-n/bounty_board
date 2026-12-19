/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.269035
+ Revised: 	2026/12/16 04:46:16.269035
*/

//! The `auto_entry` table (players armed for store events): order, idempotent arming, cascades.

use super::players::named;
use super::store_events::store_diff;
use super::{Scratch, assert_integrity, committed, failing, later, ok};
use bounty_board_entries::auto_entries::Armed;
use bounty_board_entries::ports::Arming;
use bounty_board_players::ports::Players;
use bounty_board_stores::store_events::StoreEvent;
use bounty_board_stores::testing::store_event;
use jiff::{SignedDuration, Timestamp};

/// 2026-11-21 09:00 UTC.
pub(crate) fn t0() -> Timestamp {
    "2026-11-21T09:00:00Z"
        .parse()
        .unwrap_or_else(|error| panic!("{error}"))
}

fn after(seconds: i64) -> Timestamp {
    later(t0(), SignedDuration::from_secs(seconds))
}

/// Stores `events`, then two players; returns the players' IDs.
fn seeded(scratch: &Scratch, events: &[StoreEvent]) -> (i64, i64) {
    store_diff(scratch, events, &[], t0());
    committed(scratch, |work| {
        let alba = ok(work.players().save(&named("Alba")))
            .id
            .unwrap_or_default();
        let lago = ok(work.players().save(&named("Lago")))
            .id
            .unwrap_or_default();
        (alba, lago)
    })
}

fn armed(player_id: i64, event_id: i64, armed_at: Timestamp) -> Armed {
    Armed {
        player_id,
        event_id,
        armed_at,
    }
}

#[test]
fn test_arms_come_back_in_the_order_armed() {
    let scratch = Scratch::new();
    let (alba, lago) = seeded(&scratch, &[store_event(5), store_event(6)]);
    committed(&scratch, |work| {
        ok(work.auto_entries().arm(lago, 5, after(2)));
        ok(work.auto_entries().arm(alba, 5, t0()));
        ok(work.auto_entries().arm(alba, 6, after(1)));
    });
    let expected = vec![
        armed(alba, 5, t0()),
        armed(alba, 6, after(1)),
        armed(lago, 5, after(2)),
    ];
    assert_eq!(ok(scratch.work().auto_entries().armed()), expected);
}

#[test]
fn test_arming_again_keeps_the_first_time_and_disarming_twice_is_harmless() {
    let scratch = Scratch::new();
    let (alba, _) = seeded(&scratch, &[store_event(5)]);
    committed(&scratch, |work| {
        ok(work.auto_entries().arm(alba, 5, t0()));
        ok(work.auto_entries().arm(alba, 5, after(3600)));
    });
    committed(&scratch, |work| {
        assert_eq!(ok(work.auto_entries().armed()), vec![armed(alba, 5, t0())]);
        ok(work.auto_entries().disarm(alba, 5));
        ok(work.auto_entries().disarm(alba, 5));
    });
    assert_eq!(ok(scratch.work().auto_entries().armed()), vec![]);
}

#[test]
fn test_deleting_the_player_or_the_event_deletes_the_arm() {
    let scratch = Scratch::new();
    let (alba, lago) = seeded(&scratch, &[store_event(5), store_event(6)]);
    committed(&scratch, |work| {
        ok(work.auto_entries().arm(alba, 5, t0()));
        ok(work.auto_entries().arm(lago, 6, t0()));
    });
    committed(&scratch, |work| ok(work.players().delete(alba)));
    scratch
        .raw()
        .execute("DELETE FROM store_event WHERE id = 6", [])
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(ok(scratch.work().auto_entries().armed()), vec![]);
}

#[test]
fn test_an_arm_needs_a_real_player_and_event() {
    let scratch = Scratch::new();
    let error = failing(&scratch, |work| work.auto_entries().arm(404, 404, t0()));
    assert_integrity(&error);
}
