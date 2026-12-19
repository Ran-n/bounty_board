/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.851767
+ Revised: 	2026/12/15 15:10:42.851767
*/

//! The in-memory Clavren answers what the real one answers to requests the licence never sends: the crates above
//! rely on it as on the server.

use crate::base64url::b64encode;
use crate::ports::{LicenceServer, LicenceStore};
use crate::testing::{KEY, LicenceWorld, MemoryLicenceStore, PRODUCT, TOKEN_DAYS};
use bounty_board_core::{Clock, testing::start};
use jiff::SignedDuration;
use serde_json::{Value, json};

fn error_of(world: &LicenceWorld, path: &str, body: &Value) -> (u16, Option<String>) {
    let answer = world.server.post(path, body).expect("an answer");
    (answer.status, answer.text("error").map(str::to_owned))
}

#[test]
fn unit_an_unknown_path_is_not_found() {
    let world = LicenceWorld::default();
    assert_eq!(
        error_of(&world, "/api/v2/elsewhere", &json!({})),
        (404, None)
    );
}

#[test]
fn unit_another_products_key_is_invalid() {
    let world = LicenceWorld::new();
    let body = json!({"product": "avalio-lite", "key": "BRN79YN44XQW025377Z"});
    assert_eq!(
        error_of(&world, "/api/v1/activations", &body),
        (404, Some("invalid_key".to_owned()))
    );
}

#[test]
fn unit_a_check_must_answer_its_own_challenge_with_the_device_key() {
    let world = LicenceWorld::new();
    world.licensed();
    let invalid = (401, Some("challenge_invalid".to_owned()));
    let checks = "/api/v1/activations/unknown/checks";
    assert_eq!(
        error_of(&world, checks, &json!({"challenge": "c", "nonce": "n"})),
        invalid
    );
    let state = crate::state::LicenceState::from_json(&world.store.data().expect("saved"))
        .expect("a state");
    let activation = state.activation.expect("an activation");
    let challenge = world.server.post(
        &format!("/api/v1/activations/{activation}/challenges"),
        &json!({}),
    );
    let challenge = challenge.expect("an answer");
    let id = challenge.text("challenge").expect("an ID");
    let checks = format!("/api/v1/activations/{activation}/checks");
    let wrong_nonce = json!({"challenge": id, "nonce": "AAAA", "signature": ""});
    assert_eq!(
        error_of(&world, &checks, &wrong_nonce),
        invalid,
        "a challenge is used once, right or wrong"
    );
    let challenge = world.server.post(
        &format!("/api/v1/activations/{activation}/challenges"),
        &json!({}),
    );
    let challenge = challenge.expect("an answer");
    let unsigned = json!({
        "challenge": challenge.text("challenge"), "nonce": challenge.text("nonce"), "signature": b64encode(&[0; 64]),
    });
    assert_eq!(error_of(&world, &checks, &unsigned), invalid);
}

#[test]
fn unit_the_fake_server_keeps_its_own_time_and_key() {
    let world = LicenceWorld::new();
    assert_eq!(world.server.now(), start());
    world
        .server
        .set_issued_offset(SignedDuration::from_hours(1));
    assert_eq!(
        world.server.now(),
        world.clock.now() + SignedDuration::from_hours(1)
    );
    assert_eq!(
        world.server.public_key(),
        b64encode(world.server.verifying_key().as_bytes())
    );
    assert_eq!((PRODUCT, TOKEN_DAYS), ("bounty-board", 30));
}

#[test]
#[should_panic(expected = "no licence")]
fn unit_changing_a_licence_the_server_lacks_is_a_test_bug() {
    LicenceWorld::new()
        .server
        .update_licence("BRN0000000000000000", |record| record.revoked = true);
}

#[test]
fn unit_the_memory_store_keeps_and_fails_as_told() {
    let store = MemoryLicenceStore::default();
    assert_eq!(store.load(), Ok(None));
    store.save(b"state").expect("saved");
    assert_eq!(
        (store.load(), store.saves()),
        (Ok(Some(b"state".to_vec())), 1)
    );
}

#[test]
fn unit_a_reset_frees_only_that_key() {
    let world = LicenceWorld::new();
    world.licensed();
    world.server.reset("BRN0000000000000000");
    assert_eq!(world.server.activations(), 1);
    world
        .server
        .reset(&crate::key::normalize_key(KEY).expect("a key"));
    assert_eq!(world.server.activations(), 0);
}
