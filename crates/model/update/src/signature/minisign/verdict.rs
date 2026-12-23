/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.880033
+ Revised: 	2026/12/15 20:49:48.880033
*/

//! Judging a `.minisig` against the release keys: the one that made it, and the proof that the file it covers
//! is the one the signature names.

use super::{Parsed, SIGNATURE, global_message, key_id, parse, verifying_key};
use crate::signature::{SignatureError, hashes::Prehash};
use ed25519_dalek::{Signature, VerifyingKey};

/// A signature whose trusted comment is proven, and whose file is still to be checked.
#[derive(Debug, Eq, PartialEq)]
pub struct Accepted {
    key: VerifyingKey,
    signature: [u8; 64],
}

impl Accepted {
    /// Whether the signature is over the file whose BLAKE2b-512 hash is `prehash`.
    pub fn verify_file(&self, prehash: &Prehash) -> Result<(), SignatureError> {
        self.key
            .verify_strict(prehash, &Signature::from_bytes(&self.signature))
            .map_err(|_| SignatureError::Signature)
    }
}

/// Whether `text` (a `.minisig` file) was made by one of `keys` (hex) and its trusted comment is exactly
/// `comment`. A signature none of them made is refused as such; text that isn't a signature is named as that;
/// an unreadable key among good ones hides neither.
pub fn accept<K: AsRef<str>>(
    keys: &[K],
    comment: &str,
    text: &str,
) -> Result<Accepted, SignatureError> {
    let keys: Vec<&str> = keys.iter().map(AsRef::as_ref).collect();
    let parsed = parse(text).ok_or(SignatureError::Parse(SIGNATURE))?;
    judge(&keys, &parsed, comment)
}

fn judge(keys: &[&str], parsed: &Parsed, comment: &str) -> Result<Accepted, SignatureError> {
    let mut refusal = None;
    for key in keys {
        match verifying_key(key) {
            Ok(key) if made_by(&key, parsed) => return accepted(key, parsed, comment),
            // A readable key that didn't make it: the signature is refused as such.
            Ok(_) => refusal = Some(SignatureError::Signature),
            // An unreadable key is reported only when no readable key had its say.
            Err(error) if !matches!(refusal, Some(SignatureError::Signature)) => {
                refusal = Some(error);
            }
            Err(_) => {}
        }
    }
    Err(refusal.unwrap_or(SignatureError::Signature))
}

/// The proof for the key that made `parsed`, when the trusted comment is exactly `comment`.
fn accepted(key: VerifyingKey, parsed: &Parsed, comment: &str) -> Result<Accepted, SignatureError> {
    if parsed.comment != comment {
        return Err(SignatureError::Signature);
    }
    Ok(Accepted {
        key,
        signature: parsed.signature,
    })
}

/// Whether `key` made `parsed`: its key ID is the key's, and its second signature holds.
fn made_by(key: &VerifyingKey, parsed: &Parsed) -> bool {
    parsed.key_id == key_id(key)
        && key
            .verify_strict(
                &global_message(&parsed.signature, parsed.comment),
                &Signature::from_bytes(&parsed.global),
            )
            .is_ok()
}
