/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.785245
+ Revised: 	2026/12/23 15:00:19.494206
*/

//! Ported from `tests/application/test_licence.py`, "the daily check": the device proves its key, the token is
//! renewed, and every refusal is kept; an answer that decides nothing changes nothing.

use super::activating::days;
use super::offline::advance;
use crate::licence::{Licence, NOT_AGAIN};
use crate::ports::{LicenceServer, ServerAnswer, ServerUnreachable};
use crate::status::LicenceKind;
use crate::testing::{CANONICAL, FakeClavren, FakeLicenceRecord, KEY, LicenceWorld};
use bounty_board_core::{Clock, testing::start};
use jiff::SignedDuration;
use serde_json::{Value, json};
use std::{
    sync::{Arc, OnceLock, Weak},
    time::Duration,
};

#[test]
fn test_a_check_is_due_daily() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    assert_eq!(licence.time_until_due(), Duration::from_secs(24 * 3600));
    advance(&world, SignedDuration::from_hours(23));
    assert!(!licence.needs_check());
    advance(&world, SignedDuration::from_hours(1));
    assert!(licence.needs_check());
}

#[test]
fn regression_a_next_check_past_the_last_moment_fails_unexpectedly() {
    // Python's `last_check + check_interval` raises OverflowError there; the port answered a day (fixed
    // 2026-12-15).
    let world = LicenceWorld::new();
    let licence = world.licensed();
    let late = jiff::Timestamp::MAX - SignedDuration::from_hours(24);
    licence.lock().state.last_check = Some(late);
    assert!(licence.time_until_due() > Duration::from_secs(365 * 24 * 3600));
    licence.lock().state.last_check = Some(late + SignedDuration::from_nanos(1));
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| licence.time_until_due()))
        .expect_err("OverflowError in Python");
    assert_eq!(
        bounty_board_core::panics::panic_text(panic.as_ref()),
        "date value out of range"
    );
    assert!(licence.status().licensed(), "the lock is still usable");
}

#[test]
fn test_a_check_proves_the_device_and_renews_the_token() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    advance(&world, days(20));
    let status = licence.check().expect("decided");
    assert!(status.licensed());
    assert_eq!(status.offline_until, Some(world.clock.now() + days(30)));
    assert_eq!(
        world.server.calls().last().expect("a call").1["app_version"],
        json!("0.0.0-test")
    );
}

#[test]
fn test_a_check_mends_a_clock_set_back() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    advance(&world, SignedDuration::from_hours(-3));
    assert_eq!(licence.status().kind, LicenceKind::NeedsCheck);
    assert!(licence.needs_check());
    assert!(licence.check().expect("decided").licensed());
}

#[test]
fn test_without_an_activation_there_is_nothing_to_check() {
    let world = LicenceWorld::new();
    assert_eq!(
        world.licence().check().expect("decided").kind,
        LicenceKind::NeedsActivation
    );
    assert!(world.server.calls().is_empty());
}

#[test]
fn test_a_reset_computer_is_revoked_and_can_take_a_key_again() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    world.server.reset(CANONICAL);
    assert_eq!(licence.check().expect("decided").kind, LicenceKind::Revoked);
    assert_eq!(licence.status().kind, LicenceKind::Revoked);
    assert_eq!(
        licence.time_until_due(),
        NOT_AGAIN,
        "nothing to check after a revoke"
    );
    assert!(
        licence.activate(KEY).expect("saved").licensed(),
        "the freed key works here again"
    );
}

#[test]
fn test_a_revoked_licence_locks_and_stays_locked_after_a_restart() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    world
        .server
        .update_licence(CANONICAL, |record| record.revoked = true);
    assert_eq!(licence.check().expect("decided").kind, LicenceKind::Revoked);
    assert_eq!(world.licence().status().kind, LicenceKind::Revoked);
}

#[test]
fn test_an_expired_licence_says_when_and_unlocks_once_extended() {
    let world = LicenceWorld::new();
    let ends = start() + days(3);
    world.server.set_licence(
        CANONICAL,
        FakeLicenceRecord {
            expires_at: Some(ends),
            ..FakeLicenceRecord::default()
        },
    );
    let licence = world.licensed();
    advance(&world, days(4));
    let status = licence.check().expect("decided");
    assert_eq!(
        (status.kind, status.licence_expires_at),
        (LicenceKind::Expired, Some(ends))
    );
    assert_eq!(licence.status().licence_expires_at, Some(ends));
    assert!(!licence.needs_check());
    advance(&world, days(1));
    assert!(
        licence.needs_check(),
        "checked again daily: an expiry may be extended"
    );
    world
        .server
        .update_licence(CANONICAL, |record| record.expires_at = None);
    assert!(licence.check().expect("decided").licensed());
}

/// The first refusal drops the token the date came from, so the next daily check lost it.
#[test]
fn regression_a_licence_still_expired_the_next_day_keeps_its_date() {
    let world = LicenceWorld::new();
    let ends = start() + days(3);
    world.server.set_licence(
        CANONICAL,
        FakeLicenceRecord {
            expires_at: Some(ends),
            ..FakeLicenceRecord::default()
        },
    );
    let licence = world.licensed();
    advance(&world, days(4));
    licence.check().expect("decided");
    advance(&world, days(1));
    let status = licence.check().expect("decided");
    assert_eq!(
        (status.kind, status.licence_expires_at),
        (LicenceKind::Expired, Some(ends))
    );
}

#[test]
fn test_a_withdrawn_product_locks() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    world.server.withdraw_product();
    assert_eq!(
        licence.check().expect("decided").kind,
        LicenceKind::ProductUnavailable
    );
}

#[test]
fn test_a_check_that_decides_nothing_changes_nothing() {
    let nonce = "A".repeat(43);
    let scripts: [Vec<(u16, Option<Value>)>; 7] = [
        vec![(500, Some(json!({"error": "internal_error"})))],
        vec![(200, Some(json!({"challenge": "c"})))],
        vec![(200, Some(json!({"challenge": "c", "nonce": "AAAA"})))],
        vec![
            (200, Some(json!({"challenge": "c", "nonce": nonce}))),
            (500, None),
        ],
        vec![
            (200, Some(json!({"challenge": "c", "nonce": nonce}))),
            (200, Some(json!({}))),
        ],
        vec![
            (200, Some(json!({"challenge": "c", "nonce": nonce}))),
            (200, Some(json!({"token": "x.y.z"}))),
        ],
        vec![(401, Some(json!({"error": "challenge_invalid"})))],
    ];
    for answers in scripts {
        let world = LicenceWorld::new();
        let licence = world.licensed();
        for (status, body) in answers.clone() {
            world.server.answer_next(status, body, None);
        }
        assert!(licence.check().is_err(), "{answers:?}");
        assert!(licence.status().licensed(), "{answers:?}");
    }
}

#[test]
fn test_an_unreachable_check_changes_nothing() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    world.server.go_down();
    let failed = licence.check().expect_err("undecided");
    assert!(failed.reason.contains("couldn't be reached"), "{failed}");
    assert!(licence.status().licensed());
}

#[test]
fn test_a_rate_limited_check_says_how_long_to_wait() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    world
        .server
        .answer_next(429, Some(json!({"error": "rate_limited"})), Some(300));
    let failed = licence.check().expect_err("undecided");
    assert_eq!(failed.retry_after, Some(Duration::from_secs(5 * 60)));
}

#[test]
fn regression_a_check_asked_to_wait_past_pythons_longest_fails_unexpectedly() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    world.server.answer_next(
        429,
        Some(json!({"error": "rate_limited"})),
        Some(crate::online::LONGEST_PYTHON_WAIT + 1),
    );
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| licence.check()))
        .expect_err("OverflowError in Python");
    assert_eq!(
        bounty_board_core::panics::panic_text(panic.as_ref()),
        "days=1000000000; must have magnitude <= 999999999"
    );
}

#[test]
fn test_a_check_that_cant_be_saved_changes_nothing() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    world.store.fail_saves();
    assert!(licence.check().is_err());
    world
        .server
        .update_licence(CANONICAL, |record| record.revoked = true);
    assert!(licence.check().is_err());
    assert!(
        licence.status().licensed(),
        "a refusal that couldn't be saved changes nothing either"
    );
}

/// The fake server, with something done to the licence around each request.
struct Meddling {
    server: Arc<FakeClavren>,
    licence: OnceLock<Weak<Licence>>,
    around: fn(&Licence, &str, bool),
}

impl LicenceServer for Meddling {
    fn post(&self, path: &str, body: &Value) -> Result<ServerAnswer, ServerUnreachable> {
        let licence = self
            .licence
            .get()
            .and_then(Weak::upgrade)
            .expect("the licence");
        (self.around)(&licence, path, true);
        let answer = self.server.post(path, body);
        (self.around)(&licence, path, false);
        answer
    }
}

fn meddled(world: &LicenceWorld, around: fn(&Licence, &str, bool)) -> Arc<Licence> {
    let meddling = Arc::new(Meddling {
        server: world.server.clone(),
        licence: OnceLock::new(),
        around,
    });
    let ports = crate::licence::LicencePorts {
        server: meddling.clone(),
        ..world.ports()
    };
    let licence = Arc::new(Licence::new(crate::testing::licence_config(), ports));
    meddling
        .licence
        .set(Arc::downgrade(&licence))
        .expect("set once");
    licence
}

fn activation_now(licence: &Licence, activation: &str) {
    licence.change_state(|state| state.activation = Some(activation.to_owned()));
}

#[test]
fn test_an_answer_about_an_old_activation_is_ignored() {
    let world = LicenceWorld::new();
    world.licensed();
    world
        .server
        .update_licence(CANONICAL, |record| record.revoked = true);
    let swap_then_refuse = meddled(&world, |licence, _, before| {
        if before {
            activation_now(licence, "new");
        }
    });
    let failed = swap_then_refuse.check().expect_err("undecided");
    assert!(failed.reason.contains("activation changed"), "{failed}");

    world
        .server
        .update_licence(CANONICAL, |record| record.revoked = false);
    let swap_after_challenge = meddled(&world, |licence, path, before| {
        if !before && path.ends_with("/checks") {
            activation_now(licence, "new");
        }
    });
    let failed = swap_after_challenge.check().expect_err("undecided");
    assert!(failed.reason.contains("activation changed"), "{failed}");
}
