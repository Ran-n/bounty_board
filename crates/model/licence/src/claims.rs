/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:41.597040
+ Revised: 	2026/12/15 18:44:30.226715
*/

//! A licence token's claims (`../clavren/docs/api.md`, "Tokens"), the rules a token must meet before the app runs
//! on it, and what the device signs on each check. The signature itself is checked by a [`TokenSignatures`]
//! (Ed25519 in `platform/clavren`), so the rules are written once.

use crate::base64url::{b64decode, b64encode};
use crate::ports::TokenError;
use crate::python_json::{Json, loads};
use jiff::Timestamp;

/// The first line of every check message.
pub const CHECK_MESSAGE_VERSION: &str = "clavren-check-v1";
/// The bytes of a challenge's nonce.
pub const NONCE_LENGTH: usize = 32;
/// The bytes of an Ed25519 signature.
pub const SIGNATURE_LENGTH: usize = 64;

/// What the device signs to prove it holds its key: four lines, no trailing newline.
pub fn check_message(activation: &str, challenge: &str, nonce: &[u8]) -> String {
    format!(
        "{CHECK_MESSAGE_VERSION}\n{activation}\n{challenge}\n{}",
        b64encode(nonce)
    )
}

/// A licence token's claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claims {
    /// The product code.
    pub aud: String,
    /// The activation ID.
    pub act: String,
    /// base64url of the BLAKE3 hash of the device public key.
    pub dev: String,
    pub iat: i64,
    pub exp: i64,
    pub lic_exp: Option<i64>,
    pub test: bool,
}

/// The claims a token carries, without checking its signature; `None` when it isn't a token.
///
/// Only for what a trusted check doesn't need: the server's time (`iat`) before verifying, and the expiry of a
/// licence the server just said has expired.
pub fn unverified_claims(token: &str) -> Option<Claims> {
    let parts: Vec<&str> = token.split('.').collect();
    let [_, payload, _] = parts.as_slice() else {
        return None;
    };
    let data = json_object(payload)?;
    let text = |name: &str| data.get(name).map(Json::python_str);
    Some(Claims {
        aud: text("aud")?,
        act: text("act")?,
        dev: text("dev")?,
        iat: integer(data.get("iat")?)?,
        exp: integer(data.get("exp")?)?,
        lic_exp: match data.get("lic_exp") {
            None | Some(Json::Null) => None,
            Some(value) => Some(integer(value)?),
        },
        test: data.get("test") == Some(&Json::Bool(true)),
    })
}

/// The JSON object a base64url `part` holds, as Python's `json.loads` reads it, if it holds one.
fn json_object(part: &str) -> Option<Json> {
    loads(&b64decode(part)?)
        .ok()
        .filter(|value| matches!(value, Json::Object(_)))
}

/// A whole number, `true` and `false` not counted; one past 64 bits (Python's have no limit) is held at the
/// nearest 64-bit one, which every rule decides the same way (a token that never expires, one long expired).
fn integer(value: &Json) -> Option<i64> {
    let Json::Int(digits) = value else {
        return None;
    };
    Some(digits.parse().unwrap_or(if digits.starts_with('-') {
        i64::MIN
    } else {
        i64::MAX
    }))
}

/// The moment `seconds` after the epoch, held to the range a moment can have (where Python's `from_timestamp`
/// raises past its years 1 to 9999: kept on purpose, see docs/design-decisions.md).
pub fn from_timestamp(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).unwrap_or(if seconds < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    })
}

/// The token-signing keys the app trusts, by key version (`kid`), and the check of a signature by one of them.
pub trait TokenSignatures {
    fn trusts(&self, kid: &str) -> bool;

    /// Whether `signature` over `signed` is the key `kid`'s (one it trusts).
    fn verify(&self, kid: &str, signed: &[u8], signature: &[u8; SIGNATURE_LENGTH]) -> bool;
}

/// The claims of `token` when a trusted key signed it (`EdDSA`, a JWT) for `product` and it hasn't expired at
/// `now` (Unix seconds).
pub fn verify_token(
    token: &str,
    product: &str,
    now: i64,
    keys: &dyn TokenSignatures,
) -> Result<Claims, TokenError> {
    let malformed = || TokenError::new("the token is malformed");
    let parts: Vec<&str> = token.split('.').collect();
    let [header_part, claims_part, signature_part] = parts.as_slice() else {
        return Err(malformed());
    };
    let header = json_object(header_part).ok_or_else(malformed)?;
    let text = |name: &str| header.get(name).and_then(Json::as_text);
    if text("alg").as_deref() != Some("EdDSA") || text("typ").as_deref() != Some("JWT") {
        return Err(malformed());
    }
    let kid = match text("kid") {
        Some(kid) if keys.trusts(&kid) => kid,
        _ => {
            return Err(TokenError::new(
                "the token was signed with a key this app doesn't trust",
            ));
        }
    };
    let signature: [u8; SIGNATURE_LENGTH] = b64decode(signature_part)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(malformed)?;
    if !keys.verify(
        &kid,
        format!("{header_part}.{claims_part}").as_bytes(),
        &signature,
    ) {
        return Err(TokenError::new("the token's signature is wrong"));
    }
    let claims = unverified_claims(token).ok_or_else(malformed)?;
    if claims.aud != product {
        return Err(TokenError::new("the token is for another product"));
    }
    if claims.exp <= now {
        return Err(TokenError::new("the token has expired"));
    }
    Ok(claims)
}
