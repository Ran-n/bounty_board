/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.477548
+ Revised: 	2026/12/15 16:22:10.180409
*/

//! Ported from `tests/application/test_licence.py`, "activating": a key bound to this computer, against an
//! in-memory Clavren that signs real tokens.

use crate::licence::NOT_AGAIN;
use crate::ports::LicenceStoreError;
use crate::status::LicenceKind;
use crate::testing::{
    CANONICAL, FakeLicenceRecord, KEY, LicenceWorld, MemoryLicenceStore, OTHER_KEY, licence_config,
};
use bounty_board_core::log_capture::logs;
use bounty_board_core::testing::start;
use jiff::SignedDuration;
use serde_json::json;
use std::{sync::Arc, time::Duration};

pub(super) fn days(n: i64) -> SignedDuration {
    SignedDuration::from_hours(24 * n)
}

#[test]
fn test_a_new_computer_needs_a_key() {
    let licence = LicenceWorld::new().licence();
    assert_eq!(licence.status().kind, LicenceKind::NeedsActivation);
    assert_eq!(licence.time_until_due(), NOT_AGAIN);
}

#[test]
fn test_activating_licenses_this_computer_and_survives_a_restart() {
    let world = LicenceWorld::new();
    let status = world.licence().activate(KEY).expect("saved");
    assert!(status.licensed() && !status.test);
    assert_eq!(status.offline_until, Some(start() + days(30)));
    assert_eq!(status.licence_expires_at, None);
    assert!(world.licence().status().licensed());
}

#[test]
fn test_the_key_is_sent_in_its_canonical_form_with_this_device() {
    let world = LicenceWorld::new();
    world
        .licence()
        .activate("brn 79yn 44xq wo25 377z")
        .expect("saved");
    let (path, body) = &world.server.calls()[0];
    assert_eq!(path, "/api/v1/activations");
    assert_eq!(
        (&body["key"], &body["product"]),
        (&json!(CANONICAL), &json!("bounty-board"))
    );
    assert_eq!(
        (
            &body["device_name"],
            &body["platform"],
            &body["app_version"]
        ),
        (
            &json!("TEST-PC"),
            &json!("windows-x86_64"),
            &json!("0.0.0-test")
        )
    );
}

#[test]
fn test_a_malformed_key_is_refused_without_asking_the_server() {
    let world = LicenceWorld::new();
    assert_eq!(
        world
            .licence()
            .activate("BRN-1234")
            .expect("nothing saved")
            .kind,
        LicenceKind::InvalidKey
    );
    assert!(world.server.calls().is_empty());
}

#[test]
fn test_an_unknown_key_is_invalid() {
    let licence = LicenceWorld::new().licence();
    assert_eq!(
        licence.activate(OTHER_KEY).expect("saved").kind,
        LicenceKind::InvalidKey
    );
    assert!(!licence.status().licensed());
}

#[test]
fn test_a_key_in_use_elsewhere_is_refused() {
    let world = LicenceWorld::new();
    let first = world.with_store(Arc::default()).licence();
    assert!(first.activate(KEY).expect("saved").licensed());
    let second = world.with_store(Arc::default()).licence();
    assert_eq!(
        second.activate(KEY).expect("saved").kind,
        LicenceKind::AlreadyActivatedElsewhere
    );
}

#[test]
fn test_the_same_computer_activating_again_gets_its_activation_back() {
    let world = LicenceWorld::new();
    let licence = world.licence();
    let first = licence.activate(KEY).expect("saved");
    let again = licence.activate(KEY).expect("saved");
    assert!(first.licensed() && again.licensed());
    assert_eq!(world.server.activations(), 1);
}

#[test]
fn test_a_test_licence_works_on_many_computers_and_says_so() {
    let world = LicenceWorld::new();
    world.server.set_licence(
        CANONICAL,
        FakeLicenceRecord {
            test: true,
            ..FakeLicenceRecord::default()
        },
    );
    for _ in 0..3 {
        let status = world
            .with_store(Arc::default())
            .licence()
            .activate(KEY)
            .expect("saved");
        assert!(status.licensed() && status.test);
    }
}

#[test]
fn test_a_licence_until_a_date_says_when() {
    let world = LicenceWorld::new();
    let ends = start() + days(10);
    world.server.set_licence(
        CANONICAL,
        FakeLicenceRecord {
            expires_at: Some(ends),
            ..FakeLicenceRecord::default()
        },
    );
    let status = world.licence().activate(KEY).expect("saved");
    assert_eq!(status.licence_expires_at, Some(ends));
    assert_eq!(
        status.offline_until,
        Some(ends),
        "the token never outlives the licence"
    );
}

#[test]
fn test_activation_refusals() {
    let revoked = FakeLicenceRecord {
        revoked: true,
        ..FakeLicenceRecord::default()
    };
    let expired = FakeLicenceRecord {
        expires_at: Some(start() - days(1)),
        ..FakeLicenceRecord::default()
    };
    let cases = [
        (revoked, false, LicenceKind::Revoked),
        (expired, false, LicenceKind::Expired),
        (
            FakeLicenceRecord::default(),
            true,
            LicenceKind::ProductUnavailable,
        ),
    ];
    for (record, withdrawn, kind) in cases {
        let world = LicenceWorld::new();
        world.server.set_licence(CANONICAL, record);
        if withdrawn {
            world.server.withdraw_product();
        }
        let licence = world.licence();
        assert_eq!(licence.activate(KEY).expect("saved").kind, kind);
        assert_eq!(
            licence.status().kind,
            LicenceKind::NeedsActivation,
            "a refused activation keeps nothing"
        );
    }
}

#[test]
fn test_rate_limited_says_how_long_to_wait() {
    let world = LicenceWorld::new();
    let licence = world.licence();
    world
        .server
        .answer_next(429, Some(json!({"error": "rate_limited"})), Some(120));
    let status = licence.activate(KEY).expect("saved");
    assert_eq!(
        (status.kind, status.retry_after),
        (LicenceKind::RateLimited, Some(Duration::from_secs(120)))
    );
    world
        .server
        .answer_next(429, Some(json!({"error": "rate_limited"})), None);
    assert_eq!(
        licence.activate(KEY).expect("saved").retry_after,
        Some(Duration::from_secs(60))
    );
}

#[test]
fn regression_an_activation_asked_to_wait_past_pythons_longest_fails_unexpectedly() {
    let world = LicenceWorld::new();
    let licence = world.licence();
    world
        .server
        .answer_next(429, Some(json!({"error": "rate_limited"})), Some(u64::MAX));
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| licence.activate(KEY)))
        .expect_err("OverflowError in Python");
    let text = bounty_board_core::panics::panic_text(panic.as_ref());
    assert!(text.ends_with("must have magnitude <= 999999999"), "{text}");
    assert_eq!(licence.status().kind, LicenceKind::NeedsActivation);
}

#[test]
fn test_an_unreachable_server_is_said_so() {
    let world = LicenceWorld::new();
    world.server.go_down();
    assert_eq!(
        world.licence().activate(KEY).expect("saved").kind,
        LicenceKind::Unreachable
    );
}

#[test]
fn test_an_answer_that_isnt_clavrens_is_unreachable() {
    let answers = [
        (500, Some(json!({"error": "internal_error"}))),
        (200, None),
        (201, Some(json!({"activation": "a"}))),
        (418, None),
    ];
    for (status, body) in answers {
        let world = LicenceWorld::new();
        world.server.answer_next(status, body, None);
        let licence = world.licence();
        let (outcome, logged) = logs(|| licence.activate(KEY).expect("saved"));
        assert_eq!(outcome.kind, LicenceKind::Unreachable, "HTTP {status}");
        assert!(!logged.is_empty(), "HTTP {status} is logged as an error");
    }
}

#[test]
fn test_an_activation_whose_token_cant_be_used_is_kept_and_checked_next() {
    let world = LicenceWorld::new();
    world.server.answer_next(
        201,
        Some(json!({"activation": "act-1", "token": "not.jwt"})),
        None,
    );
    let licence = world.licence();
    assert_eq!(
        licence.activate(KEY).expect("saved").kind,
        LicenceKind::NeedsCheck
    );
    assert!(
        licence.needs_check(),
        "asked again at once; the checker's backoff paces it"
    );
}

#[test]
fn test_the_device_key_is_saved_before_anything_is_sent() {
    let world = LicenceWorld::new();
    world.store.fail_saves();
    assert!(matches!(
        world.licence().activate(KEY),
        Err(LicenceStoreError::Failed(_))
    ));
    assert!(world.server.calls().is_empty());
}

#[test]
fn test_an_accepted_activation_that_cant_be_saved_is_an_error_and_can_be_retried() {
    let world = LicenceWorld::new();
    let licence = world.licence();
    licence.activate(OTHER_KEY).expect("saves the device key");
    world.store.fail_saves();
    assert!(matches!(
        licence.activate(KEY),
        Err(LicenceStoreError::Failed(_))
    ));
    assert!(!licence.status().licensed());
    world.store.allow_saves();
    assert!(
        licence.activate(KEY).expect("saved").licensed(),
        "the server knows this device again"
    );
}

#[test]
fn test_the_device_key_never_changes() {
    let world = LicenceWorld::new();
    let licence = world.licence();
    licence.activate(OTHER_KEY).expect("saved");
    licence.activate(KEY).expect("saved");
    let calls = world.server.calls();
    assert_eq!(
        calls[0].1["device_public_key"],
        calls[1].1["device_public_key"]
    );
}

#[test]
fn test_a_long_computer_name_is_cut_to_what_the_server_takes() {
    let world = LicenceWorld::new().with_store(Arc::new(MemoryLicenceStore::default()));
    let config = crate::licence::LicenceConfig {
        device_name: "X".repeat(300),
        ..licence_config()
    };
    world.licence_with(config).activate(KEY).expect("saved");
    assert_eq!(
        world.server.calls()[0].1["device_name"]
            .as_str()
            .map(str::len),
        Some(200)
    );
}

#[test]
fn unit_a_computer_without_a_name_is_a_computer() {
    let world = LicenceWorld::new();
    let config = crate::licence::LicenceConfig {
        device_name: String::new(),
        ..licence_config()
    };
    world.licence_with(config).activate(KEY).expect("saved");
    assert_eq!(world.server.calls()[0].1["device_name"], json!("computer"));
}

#[test]
fn unit_a_device_name_is_cut_by_characters_not_bytes() {
    let world = LicenceWorld::new();
    let config = crate::licence::LicenceConfig {
        device_name: "ñ".repeat(250),
        ..licence_config()
    };
    world.licence_with(config).activate(KEY).expect("saved");
    assert_eq!(
        world.server.calls()[0].1["device_name"]
            .as_str()
            .map(|name| name.chars().count()),
        Some(200)
    );
}
