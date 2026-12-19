/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.957910
+ Revised: 	2026/12/15 20:49:48.957910
*/

//! Release signatures in minisign's file format, so anyone can check a download with the `minisign` tool as
//! well as with the updater.
//!
//! A `.minisig` file has four lines:
//!
//! ```text
//! untrusted comment: <free text, not signed>
//! <base64 of "ED", the 8-byte key ID, and the signature over the file's BLAKE2b-512 hash>
//! trusted comment: <the release statement>
//! <base64 of the signature over the first signature followed by the trusted comment>
//! ```
//!
//! The trusted comment names the version, the file and its BLAKE3 hash. The updater checks it, and the
//! signature that covers it, before it downloads the build; it checks the first signature against the
//! downloaded bytes afterwards.

mod verdict;

pub use verdict::{Accepted, accept};

use super::{SignatureError, decode, hashes::Prehash, signing_key};
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, VerifyingKey};
use std::fmt::Display;

/// Marks a signature made over the file's BLAKE2b-512 hash, minisign's current mode.
const PREHASHED: [u8; 2] = *b"ED";
/// Marks an Ed25519 public key.
const KEY_ALGORITHM: [u8; 2] = *b"Ed";
const UNTRUSTED: &str = "untrusted comment: ";
const TRUSTED: &str = "trusted comment: ";
/// What an unreadable `.minisig` is reported as, in [`SignatureError::Parse`].
pub const SIGNATURE: &str = "the signature";
/// What an unreadable public key is reported as, in [`SignatureError::Parse`].
pub const RELEASE_KEY: &str = "the release key";

/// The trusted comment of a release signature: which file is which version's build. One line, so it can't be
/// split into something else.
pub fn comment(version: impl Display, asset: &str, checksum: &str) -> String {
    format!(
        "bounty-board-release-v2 version:{version} file:{asset} blake3:{}",
        checksum.to_ascii_lowercase()
    )
}

/// The 8 bytes that tell minisign which key made a signature. minisign picks them at random; here they are the
/// start of the key's BLAKE3 hash, so a key always has the same ID.
fn key_id(key: &VerifyingKey) -> [u8; 8] {
    let mut id = [0_u8; 8];
    id.copy_from_slice(&blake3::hash(key.as_bytes()).as_bytes()[..8]);
    id
}

fn verifying_key(hex: &str) -> Result<VerifyingKey, SignatureError> {
    decode::<32>(hex)
        .and_then(|bytes| VerifyingKey::from_bytes(&bytes).ok())
        .ok_or(SignatureError::Parse(RELEASE_KEY))
}

/// `key` (hex) as minisign takes it after `-P`: base64 of the algorithm, key ID and key.
pub fn public_key(key: &str) -> Result<String, SignatureError> {
    let key = verifying_key(key)?;
    let mut bytes = Vec::with_capacity(42);
    bytes.extend_from_slice(&KEY_ALGORITHM);
    bytes.extend_from_slice(&key_id(&key));
    bytes.extend_from_slice(key.as_bytes());
    Ok(STANDARD.encode(bytes))
}

/// The text of a `.minisig` file: `secret`'s signature of the file whose BLAKE2b-512 hash is `prehash`,
/// published with the trusted comment `comment`.
pub fn sign(secret: &str, comment: &str, prehash: &Prehash) -> Result<String, SignatureError> {
    if comment.contains(['\n', '\r']) {
        return Err(SignatureError::Parse("the trusted comment"));
    }
    let secret = signing_key(secret)?;
    let id = key_id(&secret.verifying_key());
    let signature = secret.sign(prehash).to_bytes();
    let global = secret.sign(&global_message(&signature, comment)).to_bytes();
    let mut first = Vec::with_capacity(74);
    first.extend_from_slice(&PREHASHED);
    first.extend_from_slice(&id);
    first.extend_from_slice(&signature);
    Ok(format!(
        "{UNTRUSTED}signature from bounty-board-sign\n{}\n{TRUSTED}{comment}\n{}\n",
        STANDARD.encode(first),
        STANDARD.encode(global)
    ))
}

/// What the second signature covers: the first signature, then the trusted comment.
fn global_message(signature: &[u8; 64], comment: &str) -> Vec<u8> {
    let mut message = signature.to_vec();
    message.extend_from_slice(comment.as_bytes());
    message
}

/// The parts of a `.minisig` file.
struct Parsed<'a> {
    key_id: [u8; 8],
    signature: [u8; 64],
    comment: &'a str,
    global: [u8; 64],
}

/// `text` as a prehashed minisign signature, or `None` when it isn't one.
fn parse(text: &str) -> Option<Parsed<'_>> {
    let mut lines = text.lines();
    lines.next()?.strip_prefix(UNTRUSTED)?;
    let first = STANDARD.decode(lines.next()?).ok()?;
    let comment = lines.next()?.strip_prefix(TRUSTED)?;
    let global = STANDARD.decode(lines.next()?).ok()?;
    if first.len() != 74 || first[..2] != PREHASHED {
        return None;
    }
    Some(Parsed {
        key_id: first[2..10].try_into().ok()?,
        signature: first[10..].try_into().ok()?,
        comment,
        global: global.try_into().ok()?,
    })
}
