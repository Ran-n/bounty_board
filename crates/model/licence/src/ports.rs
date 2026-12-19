/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:41.886006
+ Revised: 	2026/12/15 16:22:10.054587
*/

//! What the licence needs from the outside: somewhere protected to keep its state ([`LicenceStore`]), the
//! Clavren server ([`LicenceServer`]), and Ed25519 for the device key and the server's tokens
//! ([`LicenceCrypto`]). `platform/clavren` implements all three.

use crate::claims::Claims;
use serde_json::{Map, Value};

/// The saved state couldn't be read back or saved.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LicenceStoreError {
    /// Damaged, or another Windows account's, or it couldn't be written.
    #[error("{0}")]
    Failed(String),
    /// It exists but couldn't be read (another program has it open): it must not be overwritten.
    #[error("{0}")]
    Unreadable(String),
}

/// Port: the licence kept on this computer.
pub trait LicenceStore: Send + Sync {
    /// The saved state, `None` when there is none.
    fn load(&self) -> Result<Option<Vec<u8>>, LicenceStoreError>;

    /// Replaces the saved state whole.
    fn save(&self, data: &[u8]) -> Result<(), LicenceStoreError>;
}

/// No answer from the licence server (network, TLS, timeout).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ServerUnreachable(pub String);

/// The server's answer to one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAnswer {
    pub status: u16,
    /// The JSON object answered; `None` when the body isn't one (a proxy's page).
    pub body: Option<Map<String, Value>>,
    /// `Retry-After` in seconds, when given.
    pub retry_after: Option<u64>,
}

impl ServerAnswer {
    /// The JSON object an answer's body holds, read as the Python app's `httpx` reads it (`json.loads`: the
    /// encoding found from the bytes, `NaN` and `Infinity` taken); `None` when the body isn't a JSON object.
    pub fn body_from(raw: &[u8]) -> Option<Map<String, Value>> {
        crate::python_json::loads(raw).ok()?.as_object()
    }

    /// The text the answer gives as `name`, when it is non-empty text.
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.body.as_ref()?.get(name)? {
            Value::String(text) if !text.is_empty() => Some(text),
            _ => None,
        }
    }
}

/// Port: Clavren's application API.
pub trait LicenceServer: Send + Sync {
    /// POSTs `body` as JSON to `path` (`/api/v1/…`).
    fn post(&self, path: &str, body: &Value) -> Result<ServerAnswer, ServerUnreachable>;
}

/// A token the app can't run on: malformed, signed by a key it doesn't trust, for another product, expired.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct TokenError(pub String);

impl TokenError {
    pub fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

/// An Ed25519 private key's 32-byte seed.
pub type Seed = [u8; 32];
/// An Ed25519 public key.
pub type PublicKey = [u8; 32];
/// An Ed25519 signature.
pub type Signature = [u8; 64];

/// The OS's random source failed: nothing secret can be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("no random bytes: {0}")]
pub struct RandomError(pub String);

/// Port: Ed25519 for the device key and the server's tokens, BLAKE3 for the device hash.
pub trait LicenceCrypto: Send + Sync {
    /// A fresh device key's seed; an error when the OS's random source fails.
    fn new_device_key(&self) -> Result<Seed, RandomError>;

    fn public_key(&self, seed: &Seed) -> PublicKey;

    fn sign(&self, seed: &Seed, message: &[u8]) -> Signature;

    /// base64url of the BLAKE3 hash of `public_key`, as the token's `dev` claim.
    fn device_hash(&self, public_key: &PublicKey) -> String;

    /// The claims of `token` when a trusted key signed it for `product` and it hasn't expired at `now` (Unix
    /// seconds).
    fn verify_token(&self, token: &str, product: &str, now: i64) -> Result<Claims, TokenError>;
}
