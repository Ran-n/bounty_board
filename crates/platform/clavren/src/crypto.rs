/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.255651
+ Revised: 	2026/12/15 16:22:10.279902
*/

//! Ed25519 for the device key and Clavren's tokens (JWTs signed `EdDSA`), BLAKE3 for the device hash.
//!
//! The app trusts only the token-signing public keys it is built with ([`TRUSTED_KEYS`]), by key version (`kid`);
//! `clavren-admin show-public-key` on the server prints them. To move the server to a new key without locking
//! anyone out: ship a version that trusts both, then switch the server once every copy in use has it.

use crate::keys::{KeyError, TrustedKey, public_keys};
use bounty_board_licence::{
    Claims, LicenceCrypto, PublicKey, RandomError, Seed, Signature, TokenError, TokenSignatures,
    b64encode, verify_token,
};
use ed25519_dalek::{Signer, SigningKey};
use std::collections::HashMap;

/// clavren.breren.com's token-signing keys: `v1` in use, `v2` the next (2026-11-11).
pub const TRUSTED_KEYS: [(&str, &str); 2] = [
    ("v1", "j3nwtuQyGUnpr2MY888Pjx4OM92Zk5hVjNbG1vAamug"),
    ("v2", "ZHQ5452QCdy6syIlT7OfwNQLyPRKw_JB6DWQRkZUe2s"),
];

/// Fills a buffer with random bytes (the OS's, [`OS_RANDOM`]; a seam, so the tests can make it fail).
pub(crate) type RandomSource = fn(&mut [u8]) -> Result<(), getrandom::Error>;

/// The OS's random source.
pub(crate) const OS_RANDOM: RandomSource = getrandom::fill;

/// `N` bytes from `source`; an error when it fails (a broken system: nothing secret can be made).
pub(crate) fn random<const N: usize>(source: RandomSource) -> Result<[u8; N], RandomError> {
    let mut bytes = [0; N];
    source(&mut bytes).map_err(|error| RandomError(error.to_string()))?;
    Ok(bytes)
}

/// Ed25519 and BLAKE3, trusting the token-signing keys it is given.
pub struct Ed25519Crypto {
    trusted: HashMap<String, TrustedKey>,
    random: RandomSource,
}

impl Ed25519Crypto {
    /// Trusting the server's keys.
    pub fn shipped() -> Result<Self, KeyError> {
        Self::trusting(&TRUSTED_KEYS)
    }

    /// Trusting `keys` (key id, base64url public key); an error when one isn't a key.
    pub fn trusting(keys: &[(&str, &str)]) -> Result<Self, KeyError> {
        Ok(Self {
            trusted: public_keys(keys)?,
            random: OS_RANDOM,
        })
    }

    /// The crypto with its random bytes from `source`.
    #[cfg(test)]
    pub(crate) fn with_random(self, random: RandomSource) -> Self {
        Self { random, ..self }
    }
}

impl TokenSignatures for Ed25519Crypto {
    fn trusts(&self, kid: &str) -> bool {
        self.trusted.contains_key(kid)
    }

    fn verify(&self, kid: &str, signed: &[u8], signature: &[u8; 64]) -> bool {
        self.trusted
            .get(kid)
            .is_some_and(|key| key.verify(signed, signature))
    }
}

impl LicenceCrypto for Ed25519Crypto {
    fn new_device_key(&self) -> Result<Seed, RandomError> {
        random(self.random)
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
