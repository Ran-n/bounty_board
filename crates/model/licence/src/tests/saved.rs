/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.195059
+ Revised: 	2026/12/15 18:44:25.500159
*/

//! Ported from `tests/application/test_licence.py`, "saved state": damaged, another account's, or unreadable, and
//! never a secret in the log.

use crate::ports::LicenceStoreError;
use crate::status::LicenceKind;
use crate::testing::{CANONICAL, KEY, LicenceWorld, MemoryLicenceStore};
use bounty_board_core::log_capture::logs_at;
use std::sync::Arc;
use tracing::Level;

#[test]
fn test_damaged_saved_state_starts_over() {
    let world = LicenceWorld::new().with_store(Arc::new(MemoryLicenceStore::with_data(b"garbage")));
    let (kind, logged) = logs_at(Level::WARN, || world.licence().status().kind);
    assert_eq!(kind, LicenceKind::NeedsActivation);
    assert!(logged.contains("damaged"), "{logged}");
}

#[test]
fn test_another_accounts_state_starts_over() {
    let world = LicenceWorld::new();
    world.store.fail_load(Some(LicenceStoreError::Failed(
        "can't be unprotected".to_owned(),
    )));
    let (licence, logged) = logs_at(Level::WARN, || world.licence());
    assert!(logged.contains("starting over"), "{logged}");
    assert_eq!(licence.status().kind, LicenceKind::NeedsActivation);
    assert_eq!(licence.unreadable(), None);
    world.store.fail_load(None);
    assert!(licence.activate(KEY).expect("saved").licensed());
}

#[test]
fn test_unreadable_state_is_never_overwritten() {
    let world =
        LicenceWorld::new().with_store(Arc::new(MemoryLicenceStore::with_data(b"precious")));
    world.store.fail_load(Some(LicenceStoreError::Unreadable(
        "in use by another program".to_owned(),
    )));
    let (licence, logged) = logs_at(Level::ERROR, || world.licence());
    assert!(logged.contains("won't be overwritten"), "{logged}");
    assert_eq!(licence.unreadable(), Some("in use by another program"));
    assert_eq!(
        licence.activate(KEY),
        Err(LicenceStoreError::Unreadable(
            "in use by another program".to_owned()
        ))
    );
    assert_eq!(world.store.data().as_deref(), Some(&b"precious"[..]));
}

#[test]
fn test_secrets_never_reach_the_log() {
    let world = LicenceWorld::new();
    let licence = world.licence();
    let ((), logged) = logs_at(Level::TRACE, || {
        licence.activate(KEY).expect("saved");
        licence.check().expect("decided");
        world.server.reset(CANONICAL);
        licence.check().expect("decided");
    });
    assert!(
        logged.contains("licence activated"),
        "the log was captured: {logged}"
    );
    assert!(!logged.contains(CANONICAL) && !logged.contains(KEY));
    let calls = world.server.calls();
    assert!(calls.len() >= 3, "{calls:?}");
    for (_, body) in calls {
        // Python's `body.get("device_public_key", "@")`: a body without a device key checks "@" instead
        let public = body["device_public_key"].as_str().unwrap_or("@");
        assert!(!logged.contains(public), "{public} in {logged}");
    }
}

#[test]
fn regression_a_text_field_of_another_kind_keeps_the_saved_licence() {
    // Python loads `{"activation": 5}` and keeps the rest; the port called it damage and started over, losing
    // the device key and the activation (fixed 2026-12-15).
    let seed = crate::testing::fresh_seed();
    let saved = format!(
        r#"{{"device_key": "{}", "activation": 5}}"#,
        crate::b64encode(&seed)
    );
    let world =
        LicenceWorld::new().with_store(Arc::new(MemoryLicenceStore::with_data(saved.as_bytes())));
    let (licence, logged) = logs_at(Level::WARN, || world.licence());
    assert_eq!(logged, "");
    assert_eq!(licence.status().kind, LicenceKind::NeedsCheck);
    let held = licence.lock().state.clone();
    assert_eq!(held.activation.as_deref(), Some("5"));
    assert_eq!(held.device_key, Some(crate::b64encode(&seed)));
    licence.save_time_seen().expect("saved");
    let written = String::from_utf8(world.store.data().expect("saved")).expect("ASCII");
    assert!(written.contains(r#""activation":5,"#), "{written}");
}

/// The fake crypto, but the OS has no random bytes.
struct NoRandom(crate::testing::TestCrypto);

impl crate::ports::LicenceCrypto for NoRandom {
    fn new_device_key(&self) -> Result<crate::ports::Seed, crate::ports::RandomError> {
        Err(crate::ports::RandomError("the OS refused".to_owned()))
    }

    fn public_key(&self, seed: &crate::ports::Seed) -> crate::ports::PublicKey {
        self.0.public_key(seed)
    }

    fn sign(&self, seed: &crate::ports::Seed, message: &[u8]) -> crate::ports::Signature {
        self.0.sign(seed, message)
    }

    fn device_hash(&self, public_key: &crate::ports::PublicKey) -> String {
        self.0.device_hash(public_key)
    }

    fn verify_token(
        &self,
        token: &str,
        product: &str,
        now: i64,
    ) -> Result<crate::claims::Claims, crate::ports::TokenError> {
        self.0.verify_token(token, product, now)
    }
}

#[test]
fn regression_no_random_bytes_for_a_device_key_fails_the_activation() {
    // Python's `secrets.token_bytes` raised out of `activate`; the port panicked (fixed 2026-12-15). Nothing is
    // saved or sent.
    let world = LicenceWorld::new();
    let ports = crate::licence::LicencePorts {
        crypto: Arc::new(NoRandom(world.server.crypto())),
        ..world.ports()
    };
    let licence = crate::licence::Licence::new(crate::testing::licence_config(), ports);
    let (outcome, logged) = logs_at(Level::ERROR, || licence.activate(KEY));
    assert_eq!(
        outcome,
        Err(LicenceStoreError::Failed(
            "the device key can't be made: no random bytes: the OS refused".to_owned()
        ))
    );
    assert!(logged.contains("the device key can't be made"), "{logged}");
    assert_eq!(world.store.saves(), 0);
    assert!(world.server.calls().is_empty());
    assert_eq!(licence.status().kind, LicenceKind::NeedsActivation);
}

#[test]
fn regression_an_activation_of_another_kind_never_matches_a_token() {
    // Python keeps `{"activation": 7}` as a number, which never equals a token's `act` (text): the token can't
    // be used, though the port holds the activation as "7". Saved as text, the same token is used.
    let world = LicenceWorld::new();
    let state = world.licensed().lock().state.clone();
    let claims =
        crate::claims::unverified_claims(state.token.as_deref().expect("a token")).expect("claims");
    let token = world.server.sign(&serde_json::json!({
        "aud": claims.aud, "act": "7", "dev": claims.dev, "iat": claims.iat, "exp": claims.exp,
    }));
    let saved = String::from_utf8(state.to_json()).expect("ASCII");
    let activation = format!(
        r#""activation":"{}""#,
        state.activation.as_deref().expect("activated")
    );
    let with_token = saved.replace(state.token.as_deref().expect("a token"), &token);
    for (written, kind) in [
        (r#""activation":7"#, LicenceKind::NeedsCheck),
        (r#""activation":"7""#, LicenceKind::Licensed),
    ] {
        let text = with_token.replace(&activation, written);
        let store = Arc::new(MemoryLicenceStore::with_data(text.as_bytes()));
        let status = world.with_store(store).licence().status();
        assert_eq!(status.kind, kind, "{written}");
    }
}

#[test]
fn regression_an_activation_python_counts_as_false_needs_activation() {
    // `if state.activation` in Python: an empty text, a zero, false and an empty list or object need a key.
    for (saved, kind) in [
        (r#"{"activation": ""}"#, LicenceKind::NeedsActivation),
        (r#"{"activation": 0}"#, LicenceKind::NeedsActivation),
        (r#"{"activation": -0.0}"#, LicenceKind::NeedsActivation),
        (r#"{"activation": false}"#, LicenceKind::NeedsActivation),
        (r#"{"activation": []}"#, LicenceKind::NeedsActivation),
        (r#"{"activation": {}}"#, LicenceKind::NeedsActivation),
        (r#"{"activation": "0"}"#, LicenceKind::NeedsCheck),
        (r#"{"activation": 1}"#, LicenceKind::NeedsCheck),
        (r#"{"activation": [0]}"#, LicenceKind::NeedsCheck),
        (r#"{"activation": NaN}"#, LicenceKind::NeedsCheck),
    ] {
        let world = LicenceWorld::new()
            .with_store(Arc::new(MemoryLicenceStore::with_data(saved.as_bytes())));
        assert_eq!(world.licence().status().kind, kind, "{saved}");
    }
}
