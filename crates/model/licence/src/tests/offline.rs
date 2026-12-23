/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.119380
+ Revised: 	2026/12/15 18:44:25.559856
*/

//! Ported from `tests/application/test_licence.py`, "offline": 30 days on the saved licence, and a clock set back.

use super::activating::days;
use crate::status::LicenceKind;
use crate::testing::{KEY, LicenceWorld};
use bounty_board_core::Clock;
use jiff::SignedDuration;

/// Moves the world's clock by `by` (back when negative).
pub(super) fn advance(world: &LicenceWorld, by: SignedDuration) {
    world.clock.set(world.clock.now() + by);
}

fn hours(n: i64) -> SignedDuration {
    SignedDuration::from_hours(n)
}

fn minutes(n: i64) -> SignedDuration {
    SignedDuration::from_mins(n)
}

#[test]
fn test_it_runs_offline_for_thirty_days_then_needs_a_check() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    world.server.go_down();
    advance(&world, days(29) + hours(23));
    assert!(licence.status().licensed());
    advance(&world, hours(2));
    assert_eq!(licence.status().kind, LicenceKind::NeedsCheck);
}

#[test]
fn regression_an_offset_to_before_year_one_judges_by_the_system_clock() {
    // Python's server_now overflows there and takes `now`: the expired token needs a check (fixed 2026-12-15).
    let world = LicenceWorld::new();
    let licence = world.licensed();
    licence.lock().state.clock_offset_seconds = -100_000_000_000;
    advance(&world, days(31));
    assert_eq!(licence.status().kind, LicenceKind::NeedsCheck);
}

#[test]
fn test_a_clock_set_back_needs_a_check() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    advance(&world, hours(5));
    assert!(licence.status().licensed());
    advance(&world, hours(-2));
    assert_eq!(licence.status().kind, LicenceKind::NeedsCheck);
}

#[test]
fn test_a_clock_set_back_between_runs_is_noticed() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    advance(&world, hours(5));
    licence.status();
    licence.save_time_seen().expect("saved");
    advance(&world, hours(-2));
    assert_eq!(world.licence().status().kind, LicenceKind::NeedsCheck);
}

#[test]
fn test_small_steps_back_add_up_to_a_check() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    for _ in 0..3 {
        advance(&world, minutes(25));
        licence.status();
        advance(&world, minutes(-25));
        licence.status();
    }
    assert_eq!(licence.status().kind, LicenceKind::NeedsCheck);
}

#[test]
fn test_a_clock_that_is_simply_wrong_still_works() {
    let world = LicenceWorld::new();
    world.server.set_issued_offset(days(-400)); // this computer is 400 days ahead of the server
    let licence = world.licence();
    assert!(licence.activate(KEY).expect("saved").licensed());
    advance(&world, days(29));
    assert!(licence.status().licensed());
}

#[test]
fn test_a_clock_set_back_before_the_check_doesnt_stretch_the_token() {
    let world = LicenceWorld::new();
    let licence = world.licence();
    advance(&world, days(-20)); // set back, then checked: the server's time is measured again
    licence.activate(KEY).expect("saved");
    advance(&world, days(30) + hours(1));
    assert_eq!(licence.status().kind, LicenceKind::NeedsCheck);
}

#[test]
fn test_time_seen_is_saved_only_when_it_moved() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    let saves = world.store.saves();
    let seen_after = |by: SignedDuration| {
        advance(&world, by);
        licence.status();
        licence.save_time_seen().expect("saved");
        world.store.saves()
    };
    assert_eq!(seen_after(minutes(5)), saves);
    assert_eq!(seen_after(minutes(6)), saves + 1);
    assert_eq!(
        seen_after(minutes(-1)),
        saves + 2,
        "a step back is saved at once"
    );
}

#[test]
fn test_the_first_time_seen_is_saved() {
    let world = LicenceWorld::new();
    let licence = world.licence();
    licence.status();
    licence.save_time_seen().expect("saved");
    assert_eq!(world.store.saves(), 1);
}

#[test]
fn unit_nothing_seen_is_nothing_to_save() {
    let world = LicenceWorld::new();
    world.licence().save_time_seen().expect("nothing to save");
    assert_eq!(world.store.saves(), 0);
}

#[test]
fn test_server_time_follows_the_measured_offset() {
    let world = LicenceWorld::new();
    world.server.set_issued_offset(hours(3));
    let licence = world.licence();
    licence.activate(KEY).expect("saved");
    assert_eq!(licence.server_time(), world.clock.now() + hours(3));
}
