/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:55.197746
+ Revised: 	2026/12/16 00:08:21.838012
*/

//! The 0.x copies' release signature (`adapters/release_signing.py`), written for the bridge zip only
//! (docs/rust-rewrite.md, "Bridge from the Python updater").
//!
//! A 0.x copy checks the `.sig` beside the zip before it downloads it: an Ed25519 signature of the BLAKE3 hex its
//! `.b3` holds, with the old release key, written as unpadded base64url and a newline. The copies trust the key
//! pinned here as `r1`; this crate signs with its secret half (base64url, `platform/clavren`'s key text) and checks
//! what it signed the way those copies do.

use bounty_board_clavren::keys::{KeyError, TrustedKey, public_keys};
use bounty_board_licence::{b64decode, b64encode};
use ed25519_dalek::{Signer, SigningKey};

/// The public keys 0.x copies check a `.sig` against, by key id; `r1` signs the releases from 2026-11-14.
pub const BRIDGE_KEYS: [(&str, &str); 1] = [("r1", "4hd_tVJxL6goNr6wvoLAJGRJ6xuvk46b6Q7t3erMR2s")];
/// A signature is 64 bytes; unpadded base64url writes those as 86 characters (a padded one would be 88).
pub const SIGNATURE_CHARS: usize = 86;

/// A `.sig` that doesn't check out. The text says why; it is for the log or the terminal, never the screen.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct BridgeError(&'static str);

/// What a signature that isn't one is refused with.
const NOT_A_SIGNATURE: BridgeError = BridgeError("it isn't an Ed25519 signature");
/// What a signature none of the trusted keys made is refused with.
const UNTRUSTED: BridgeError = BridgeError("it doesn't match the checksum under any trusted key");

/// The `.sig` text for `digest` (the hex digits of a `.b3`), signed with `key`.
pub fn signature_file(key: &SigningKey, digest: &str) -> String {
    format!("{}\n", b64encode(&key.sign(digest.as_bytes()).to_bytes()))
}

/// Checks `.sig` files the way a 0.x copy does.
#[derive(Debug, Clone)]
pub struct BridgeVerifier {
    keys: Vec<TrustedKey>,
}

impl BridgeVerifier {
    /// `trusted`: base64url public keys by key id; an error naming the id when one isn't a key.
    pub fn new(trusted: &[(&str, &str)]) -> Result<Self, KeyError> {
        Ok(Self {
            keys: public_keys(trusted)?.into_values().collect(),
        })
    }

    /// The verifier of the 0.x copies themselves, trusting [`BRIDGE_KEYS`].
    pub fn pinned() -> Self {
        Self::new(&BRIDGE_KEYS).expect("the pinned key is a key")
    }

    /// Returns when `signature` (the bytes of a `.sig`) is a signature of `digest` by one of the trusted keys.
    pub fn check(&self, digest: &str, signature: &[u8]) -> Result<(), BridgeError> {
        let raw = signature_bytes(signature)?;
        let accepted = self
            .keys
            .iter()
            .any(|key| key.verify(digest.as_bytes(), &raw));
        accepted.then_some(()).ok_or(UNTRUSTED)
    }
}

/// `data` without the white space Python's `bytes.strip()` removes around it: ASCII space, tab, line feed,
/// carriage return, form feed and also the vertical tab, which `trim_ascii` keeps.
fn strip(data: &[u8]) -> &[u8] {
    let space = |byte: &u8| byte.is_ascii_whitespace() || *byte == 0x0b;
    let start = data
        .iter()
        .position(|byte| !space(byte))
        .unwrap_or(data.len());
    let end = data
        .iter()
        .rposition(|byte| !space(byte))
        .map_or(start, |last| last + 1);
    &data[start..end]
}

/// The 64 signature bytes in a `.sig`'s content: 86 base64url characters, around optional white space.
fn signature_bytes(data: &[u8]) -> Result<[u8; 64], BridgeError> {
    let text = strip(data);
    let alphabet = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_';
    if text.len() != SIGNATURE_CHARS || !text.iter().all(alphabet) {
        return Err(NOT_A_SIGNATURE);
    }
    std::str::from_utf8(text)
        .ok()
        .and_then(b64decode)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(NOT_A_SIGNATURE)
}
