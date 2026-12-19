/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.359533
+ Revised: 	2026/12/15 15:10:43.359533
*/

//! Ported from `tests/application/test_licence.py`, "tokens that can't be run on": a saved token that isn't this
//! computer's, or isn't the server's, needs an online check.

use crate::base64url::b64decode;
use crate::state::LicenceState;
use crate::status::LicenceKind;
use crate::testing::{FakeClavren, LicenceWorld, fresh_seed};
use ed25519_dalek::SigningKey;
use serde_json::{Value, json};

fn saved_state(world: &LicenceWorld) -> LicenceState {
    LicenceState::from_json(&world.store.data().expect("a saved state")).expect("a state")
}

fn saved_with_token(world: &LicenceWorld, token: String) {
    let mut state = saved_state(world);
    state.token = Some(token);
    world.store.set_data(&state.to_json());
}

fn claims_of(state: &LicenceState) -> Value {
    let token = state.token.as_deref().expect("a token");
    let payload = token.split('.').nth(1).expect("a payload");
    serde_json::from_slice(&b64decode(payload).expect("base64url")).expect("JSON")
}

fn with(claims: &Value, name: &str, value: &str) -> Value {
    let mut changed = claims.clone();
    changed[name] = json!(value);
    changed
}

type Tamper = fn(&FakeClavren, &Value) -> String;

#[test]
fn test_a_token_that_isnt_this_computers_needs_a_check() {
    let tampers: [(&str, Tamper); 6] = [
        ("other product", |server, claims| {
            server.sign(&with(claims, "aud", "avalio-lite"))
        }),
        ("other activation", |server, claims| {
            server.sign(&with(claims, "act", "another"))
        }),
        ("other device", |server, claims| {
            server.sign(&with(claims, "dev", "another-device"))
        }),
        ("untrusted key", |server, claims| {
            server.sign_as(claims, "v9", server.signing_key())
        }),
        ("foreign signature", |server, claims| {
            server.sign_as(claims, server.kid(), &SigningKey::from_bytes(&fresh_seed()))
        }),
        ("tampered", |server, claims| {
            let token = server.sign(claims);
            format!("{}AAAA", &token[..token.len() - 4])
        }),
    ];
    for (name, tamper) in tampers {
        let world = LicenceWorld::new();
        world.licensed();
        let claims = claims_of(&saved_state(&world));
        saved_with_token(&world, tamper(&world.server, &claims));
        assert_eq!(
            world.licence().status().kind,
            LicenceKind::NeedsCheck,
            "{name}"
        );
    }
}

#[test]
fn unit_a_saved_device_key_that_isnt_one_needs_a_check() {
    let world = LicenceWorld::new();
    world.licensed();
    let mut state = saved_state(&world);
    state.device_key = Some("short".to_owned());
    world.store.set_data(&state.to_json());
    assert_eq!(world.licence().status().kind, LicenceKind::NeedsCheck);
}
