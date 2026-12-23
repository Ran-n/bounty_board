/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.308880
+ Revised: 	2026/12/15 15:55:33.077144
*/

//! Ed25519 and BLAKE3 for the tests, as `platform/clavren`'s crypto does them, with device keys that differ on
//! every call but come from a counter, not the OS.

use crate::base64url::b64encode;
use crate::claims::{Claims, SIGNATURE_LENGTH, TokenSignatures, verify_token};
use crate::ports::{LicenceCrypto, PublicKey, RandomError, Seed, Signature, TokenError};
use ed25519_dalek::{Signer, SigningKey, Verifier, VerifyingKey};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
};

/// A seed no other call gives.
pub fn fresh_seed() -> Seed {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    *blake3::hash(format!("bounty-board test seed {n}").as_bytes()).as_bytes()
}

/// Trusts the token-signing keys it is given, by key version.
pub struct TestCrypto {
    trusted: HashMap<String, VerifyingKey>,
}

impl TestCrypto {
    pub fn trusting(kid: &str, key: VerifyingKey) -> Self {
        Self {
            trusted: HashMap::from([(kid.to_owned(), key)]),
        }
    }
}

impl TokenSignatures for TestCrypto {
    fn trusts(&self, kid: &str) -> bool {
        self.trusted.contains_key(kid)
    }

    fn verify(&self, kid: &str, signed: &[u8], signature: &[u8; SIGNATURE_LENGTH]) -> bool {
        let signature = ed25519_dalek::Signature::from_bytes(signature);
        self.trusted
            .get(kid)
            .is_some_and(|key| key.verify(signed, &signature).is_ok())
    }
}

impl LicenceCrypto for TestCrypto {
    fn new_device_key(&self) -> Result<Seed, RandomError> {
        Ok(fresh_seed())
    }

    fn public_key(&self, seed: &Seed) -> PublicKey {
        SigningKey::from_bytes(seed).verifying_key().to_bytes()
    }

    fn sign(&self, seed: &Seed, message: &[u8]) -> Signature {
        SigningKey::from_bytes(seed).sign(message).to_bytes()
    }

    fn device_hash(&self, public_key: &PublicKey) -> String {
        b64encode(blake3::hash(public_key).as_bytes())
    }

    fn verify_token(&self, token: &str, product: &str, now: i64) -> Result<Claims, TokenError> {
        verify_token(token, product, now, self)
    }
}
