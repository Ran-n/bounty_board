/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.044415
+ Revised: 	2026/12/20 15:33:07.312673
*/

//! Proving a release was published by Bounty Board's maintainer, not only by whoever controls a forge.
//!
//! A `.b3` checksum comes from the same release as the build, so it only catches a damaged download. Each build
//! also has a `.minisig`: an Ed25519 signature in minisign's format, made with a key that never leaves the
//! maintainer's machine. It covers the file's bytes and a comment naming the version, the file and its BLAKE3
//! hash. The version and name are signed too, so a genuine older build can't be offered in place of the one the
//! release names.
//!
//! - [`minisign`]: the format the updater reads and anyone can check with `minisign`.
//! - [`hashes`]: the two hashes of a file that the proof rests on.
//!
//! The 0.x copies' own format (an Ed25519 signature of the `.b3`'s hash) is only ever written, by
//! `tools/release`, never accepted here.

pub mod hashes;
pub mod minisign;

use ed25519_dalek::SigningKey;
use hashes::Hashes;
use std::fmt::Display;

/// Why a key or signature was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SignatureError {
    /// The named thing (the signature, the release key, the secret key, the trusted comment) can't be read.
    #[error("{0} can't be read")]
    Parse(&'static str),
    /// Well formed, but made by no trusted key, or for another file.
    #[error("it isn't signed by a trusted key for this file")]
    Signature,
    /// The system gave no random bytes for a new key.
    #[error("the system gave no random bytes ({0})")]
    Random(String),
}

/// The public halves of the release keys, in hex; a release signed by either is trusted. Releases are signed
/// with the first; the second is a backup kept apart. The README publishes both in minisign's form.
pub const RELEASE_KEYS: &[&str] = &[
    "4acb90424e05263be12e6dbc709c3d9d3dc5811976374a2e88e40281b55d7869",
    "d46f26339aebe2491973d175a141725d65d30fc1b5f0dd5e5bf704b6964b12e0",
];

/// The variable a debug build reads a test's public key from, instead of [`RELEASE_KEYS`].
pub const KEY_ENV: &str = "BOUNTY_BOARD_UPDATE_KEY";

/// The keys a download may be signed with. Debug builds honour [`KEY_ENV`], so tests can sign their own
/// releases; a release build only trusts the keys it was compiled with.
pub fn release_keys() -> Vec<String> {
    if cfg!(debug_assertions)
        && let Ok(key) = std::env::var(KEY_ENV)
    {
        return vec![key];
    }
    RELEASE_KEYS.iter().copied().map(String::from).collect()
}

/// The text of the `.minisig` file for `asset`, the build of `version` whose hashes are `hashes`, signed with
/// `secret`.
pub fn sign_release(
    secret: &str,
    version: impl Display,
    asset: &str,
    hashes: &Hashes,
) -> Result<String, SignatureError> {
    minisign::sign(
        secret,
        &minisign::comment(version, asset, &hashes.checksum),
        &hashes.prehash,
    )
}

/// A new secret key, in hex, from the system's random source.
pub fn generate() -> Result<String, SignatureError> {
    let mut seed = [0_u8; 32];
    getrandom::fill(&mut seed).map_err(|error| SignatureError::Random(error.to_string()))?;
    Ok(encode(&seed))
}

/// The public key, in hex, that verifies what `secret` signs.
pub fn public_key(secret: &str) -> Result<String, SignatureError> {
    Ok(encode(signing_key(secret)?.verifying_key().as_bytes()))
}

/// What a secret key that isn't one is reported as, in [`SignatureError::Parse`].
pub const SECRET_KEY: &str = "the secret key";

fn signing_key(secret: &str) -> Result<SigningKey, SignatureError> {
    decode::<32>(secret)
        .map(|seed| SigningKey::from_bytes(&seed))
        .ok_or(SignatureError::Parse(SECRET_KEY))
}

/// `bytes` in lowercase hex.
pub fn encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `text` (surrounding white space ignored) as exactly `N` bytes of hex.
pub fn decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    let text = text.trim();
    if text.len() != 2 * N || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0_u8; N];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * index..2 * index + 2], 16).ok()?;
    }
    Some(bytes)
}

/// A fixed throwaway key pair for tests: `(secret, public)`, both hex.
#[cfg(any(test, feature = "test-support"))]
pub fn test_keys() -> (String, String) {
    let secret = encode(&[7_u8; 32]);
    let public = public_key(&secret).unwrap_or_default();
    (secret, public)
}
