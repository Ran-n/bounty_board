/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.226557
+ Revised: 	2026/12/15 15:10:42.226557
*/

//! `/api/v1/activations`, challenges and checks, as Clavren answers them, with tokens signed by a real Ed25519
//! key. It can be taken down (every call fails to connect) or told its next answers.

use super::crypto::{TestCrypto, fresh_seed};
use super::{CANONICAL, PRODUCT, TOKEN_DAYS, locked};
use crate::base64url::{b64decode, b64encode};
use crate::claims::check_message;
use crate::ports::{LicenceCrypto, LicenceServer, ServerAnswer, ServerUnreachable};
use crate::state_json::isoformat;
use bounty_board_core::Clock;
use ed25519_dalek::{Signer, SigningKey, Verifier, VerifyingKey};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

/// One licence as the fake server keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FakeLicenceRecord {
    pub test: bool,
    pub expires_at: Option<Timestamp>,
    pub revoked: bool,
    /// The device public key (base64url) it is bound to; a test licence binds none.
    pub device: Option<String>,
}

/// A scripted answer: status, body, `Retry-After`.
type Scripted = (u16, Option<Value>, Option<u64>);

#[derive(Default)]
struct World {
    licences: HashMap<String, FakeLicenceRecord>,
    /// Activation ID → (licence key, device public key).
    activations: HashMap<String, (String, String)>,
    /// Challenge ID → (activation, nonce).
    challenges: HashMap<String, (String, String)>,
    product_withdrawn: bool,
    down: bool,
    answers: VecDeque<Scripted>,
    calls: Vec<(String, Value)>,
    /// How far the server's clock is ahead of the computer's.
    issued_offset: SignedDuration,
}

/// Clavren in memory.
pub struct FakeClavren {
    clock: Arc<dyn Clock>,
    kid: String,
    signing: SigningKey,
    world: Mutex<World>,
}

/// A fresh ID, shaped as Clavren's UUIDs.
fn uuid() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!(
        "01900000-0000-7000-8000-{:012x}",
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

fn answer(status: u16, body: Value) -> ServerAnswer {
    ServerAnswer {
        status,
        body: body.as_object().cloned(),
        retry_after: None,
    }
}

impl FakeClavren {
    /// The server with key version `test` and one licence, [`CANONICAL`].
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        let world = World {
            licences: HashMap::from([(CANONICAL.to_owned(), FakeLicenceRecord::default())]),
            ..World::default()
        };
        Self {
            clock,
            kid: "test".to_owned(),
            signing: SigningKey::from_bytes(&fresh_seed()),
            world: Mutex::new(world),
        }
    }

    /// The token-signing public key, base64url.
    pub fn public_key(&self) -> String {
        b64encode(self.signing.verifying_key().as_bytes())
    }

    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing.verifying_key()
    }

    pub fn signing_key(&self) -> &SigningKey {
        &self.signing
    }

    pub fn kid(&self) -> &str {
        &self.kid
    }

    /// Crypto that trusts this server's key.
    pub fn crypto(&self) -> TestCrypto {
        TestCrypto::trusting(&self.kid, self.verifying_key())
    }

    /// The server's time.
    pub fn now(&self) -> Timestamp {
        let offset = locked(&self.world).issued_offset;
        self.clock.now() + offset
    }

    /// Puts the server's clock `offset` ahead of the computer's.
    pub fn set_issued_offset(&self, offset: SignedDuration) {
        locked(&self.world).issued_offset = offset;
    }

    pub fn set_licence(&self, key: &str, record: FakeLicenceRecord) {
        locked(&self.world).licences.insert(key.to_owned(), record);
    }

    /// Changes the licence `key` (one the server has).
    pub fn update_licence(&self, key: &str, change: impl FnOnce(&mut FakeLicenceRecord)) {
        let mut world = locked(&self.world);
        let record = world.licences.get_mut(key);
        change(record.unwrap_or_else(|| panic!("the fake server has no licence {key}")));
    }

    pub fn withdraw_product(&self) {
        locked(&self.world).product_withdrawn = true;
    }

    /// Every call fails to connect from now on.
    pub fn go_down(&self) {
        locked(&self.world).down = true;
    }

    pub fn come_back(&self) {
        locked(&self.world).down = false;
    }

    /// The next answer is this one, whatever is asked.
    pub fn answer_next(&self, status: u16, body: Option<Value>, retry_after: Option<u64>) {
        locked(&self.world)
            .answers
            .push_back((status, body, retry_after));
    }

    /// Every request, as (path, body).
    pub fn calls(&self) -> Vec<(String, Value)> {
        locked(&self.world).calls.clone()
    }

    /// How many activations the server holds.
    pub fn activations(&self) -> usize {
        locked(&self.world).activations.len()
    }

    /// The seller frees the key: its activations end.
    pub fn reset(&self, key: &str) {
        let mut world = locked(&self.world);
        if let Some(record) = world.licences.get_mut(key) {
            record.device = None;
        }
        world.activations.retain(|_, (licence, _)| licence != key);
    }

    /// `claims` as a token signed by this server's key.
    pub fn sign(&self, claims: &Value) -> String {
        self.sign_as(claims, &self.kid, &self.signing)
    }

    /// `claims` as a token with key version `kid`, signed by `key`.
    pub fn sign_as(&self, claims: &Value, kid: &str, key: &SigningKey) -> String {
        let header = b64encode(
            json!({"alg": "EdDSA", "typ": "JWT", "kid": kid})
                .to_string()
                .as_bytes(),
        );
        let payload = b64encode(claims.to_string().as_bytes());
        let signature = key.sign(format!("{header}.{payload}").as_bytes());
        format!("{header}.{payload}.{}", b64encode(&signature.to_bytes()))
    }

    fn error(&self, world: &World, status: u16, code: &str) -> ServerAnswer {
        let now = isoformat(self.now_in(world));
        answer(
            status,
            json!({"error": code, "message": code, "server_time": now}),
        )
    }

    fn refusal(&self, world: &World, record: &FakeLicenceRecord) -> Option<ServerAnswer> {
        if world.product_withdrawn {
            return Some(self.error(world, 403, "product_unavailable"));
        }
        if record.revoked {
            return Some(self.error(world, 403, "licence_revoked"));
        }
        let expired = record
            .expires_at
            .is_some_and(|ends| ends <= self.now_in(world));
        expired.then(|| self.error(world, 403, "licence_expired"))
    }

    fn now_in(&self, world: &World) -> Timestamp {
        self.clock.now() + world.issued_offset
    }

    fn activate(&self, world: &mut World, body: &Value) -> ServerAnswer {
        let key = body["key"].as_str().unwrap_or_default().to_owned();
        let found = (body["product"] == PRODUCT).then(|| world.licences.get(&key).cloned());
        let Some(record) = found.flatten() else {
            return self.error(world, 404, "invalid_key");
        };
        if let Some(refused) = self.refusal(world, &record) {
            return refused;
        }
        let device = body["device_public_key"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if !record.test {
            if record.device.as_ref().is_some_and(|bound| *bound != device) {
                return self.error(world, 409, "already_activated");
            }
            world.licences.entry(key.clone()).or_default().device = Some(device.clone());
        }
        let pair = (key, device);
        let existing = world.activations.iter().find(|(_, bound)| **bound == pair);
        let (activation, status) =
            existing.map_or_else(|| (uuid(), 201), |(id, _)| (id.clone(), 200));
        world.activations.insert(activation.clone(), pair);
        answer(status, self.token_answer(world, &activation))
    }

    fn challenge(&self, world: &mut World, activation: &str) -> ServerAnswer {
        if !world.activations.contains_key(activation) {
            return self.error(world, 403, "activation_revoked");
        }
        let (challenge, nonce) = (uuid(), b64encode(&fresh_seed()));
        world
            .challenges
            .insert(challenge.clone(), (activation.to_owned(), nonce.clone()));
        answer(
            200,
            json!({"challenge": challenge, "nonce": nonce, "expires_at": "", "server_time": ""}),
        )
    }

    fn check(&self, world: &mut World, activation: &str, body: &Value) -> ServerAnswer {
        let challenge = body["challenge"].as_str().unwrap_or_default();
        let nonce = body["nonce"].as_str().unwrap_or_default();
        let expected = world.challenges.remove(challenge);
        let Some((key, device)) = world.activations.get(activation).cloned() else {
            return self.error(world, 401, "challenge_invalid");
        };
        if expected != Some((activation.to_owned(), nonce.to_owned())) {
            return self.error(world, 401, "challenge_invalid");
        }
        let message = check_message(activation, challenge, &b64decode(nonce).unwrap_or_default());
        if !signed_by(
            &device,
            body["signature"].as_str().unwrap_or_default(),
            message.as_bytes(),
        ) {
            return self.error(world, 401, "challenge_invalid");
        }
        let record = world.licences.get(&key).cloned().unwrap_or_default();
        if let Some(refused) = self.refusal(world, &record) {
            return refused;
        }
        answer(200, self.token_answer(world, activation))
    }

    fn token_answer(&self, world: &World, activation: &str) -> Value {
        let (key, device) = &world.activations[activation];
        let record = world.licences.get(key).cloned().unwrap_or_default();
        let now = self.now_in(world);
        let issued = now.as_second();
        let mut expires = issued + TOKEN_DAYS * 86_400;
        if let Some(ends) = record.expires_at {
            expires = expires.min(ends.as_second());
        }
        let public: [u8; 32] = b64decode(device)
            .and_then(|bytes| bytes.try_into().ok())
            .unwrap_or_default();
        let mut claims = json!({
            "iss": "https://clavren.test", "aud": PRODUCT, "sub": uuid(), "act": activation,
            "dev": self.crypto().device_hash(&public), "iat": issued, "exp": expires, "jti": uuid(),
        });
        if let Some(ends) = record.expires_at {
            claims["lic_exp"] = json!(ends.as_second());
        }
        if record.test {
            claims["test"] = json!(true);
        }
        json!({
            "activation": activation, "token": self.sign(&claims), "token_expires_at": "",
            "licence_expires_at": null, "server_time": isoformat(now),
        })
    }
}

/// Whether `signature` (base64url) over `message` is the device key's (base64url).
fn signed_by(device: &str, signature: &str, message: &[u8]) -> bool {
    let key = b64decode(device)
        .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
        .and_then(|bytes| VerifyingKey::from_bytes(&bytes).ok());
    let signature =
        b64decode(signature).and_then(|bytes| ed25519_dalek::Signature::from_slice(&bytes).ok());
    key.zip(signature)
        .is_some_and(|(key, signature)| key.verify(message, &signature).is_ok())
}

impl LicenceServer for FakeClavren {
    fn post(&self, path: &str, body: &Value) -> Result<ServerAnswer, ServerUnreachable> {
        let mut world = locked(&self.world);
        world.calls.push((path.to_owned(), body.clone()));
        if world.down {
            return Err(ServerUnreachable("connection refused".to_owned()));
        }
        if let Some((status, body, retry_after)) = world.answers.pop_front() {
            let body = body.and_then(|body| body.as_object().cloned());
            return Ok(ServerAnswer {
                status,
                body,
                retry_after,
            });
        }
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        Ok(match parts.as_slice() {
            ["api", "v1", "activations"] => self.activate(&mut world, body),
            [_, _, _, activation, "challenges"] => self.challenge(&mut world, activation),
            [_, _, _, activation, "checks"] => self.check(&mut world, activation, body),
            _ => answer(404, Value::Null),
        })
    }
}
