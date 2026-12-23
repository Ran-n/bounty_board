/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.395757
+ Revised: 	2026/12/15 16:22:10.247188
*/

//! Ed25519 keys kept as text: unpadded base64url, the way every binary value of the protocol is written
//! ([`bounty_board_licence::b64encode`]). Shared by the licence server's tokens and the signed releases, so both
//! read and refuse a key the same way.

use bounty_board_licence::{b64decode, b64encode};
use ed25519_dalek::{Signature, SigningKey, Verifier, VerifyingKey};
use std::collections::HashMap;

/// An Ed25519 public or private key, as raw bytes.
pub const KEY_BYTES: usize = 32;

/// A key that isn't one: named by its key id, never shown.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct KeyError(String);

fn raw(text: &str) -> Option<[u8; KEY_BYTES]> {
    b64decode(text)?.try_into().ok()
}

/// A trusted Ed25519 public key: any 32 bytes, as the Python app's `cryptography` loads them. 32 bytes that are
/// not a point of the curve load too and verify nothing, so a token signed for them is refused as a wrong
/// signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrustedKey([u8; KEY_BYTES]);

impl TrustedKey {
    /// The key's raw bytes.
    pub fn as_bytes(&self) -> &[u8; KEY_BYTES] {
        &self.0
    }

    /// Whether `signature` is this key's over `signed`; never for a key that isn't a point of the curve.
    pub fn verify(&self, signed: &[u8], signature: &[u8; 64]) -> bool {
        let signature = Signature::from_bytes(signature);
        VerifyingKey::from_bytes(&self.0).is_ok_and(|key| key.verify(signed, &signature).is_ok())
    }
}

/// The public keys written as `texts` (key id, base64url), by the same id; an error naming the id when one isn't
/// 32 bytes of base64url.
pub fn public_keys(texts: &[(&str, &str)]) -> Result<HashMap<String, TrustedKey>, KeyError> {
    texts
        .iter()
        .map(|(kid, text)| {
            let key = raw(text).map(TrustedKey);
            key.map(|key| ((*kid).to_owned(), key)).ok_or_else(|| {
                KeyError(format!(
                    "trusted key {kid} is not a 32-byte base64url Ed25519 key"
                ))
            })
        })
        .collect()
}

/// The private key written as `text` (its raw 32 bytes, base64url). The error never includes the text itself.
pub fn private_key(text: &str) -> Result<SigningKey, KeyError> {
    raw(text)
        .map(|bytes| SigningKey::from_bytes(&bytes))
        .ok_or_else(|| KeyError("not a 32-byte base64url Ed25519 private key".to_owned()))
}

/// A public key as text, the form [`public_keys`] reads back.
pub fn public_text(key: &VerifyingKey) -> String {
    b64encode(key.as_bytes())
}
