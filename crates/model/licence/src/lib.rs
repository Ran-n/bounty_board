/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.051319
+ Revised: 	2026/12/20 16:16:04.280475
*/

//! The Clavren licence: the key format, the signed claims, when the app locks, and the checks against the
//! licence server (through the `LicenceServer`, `LicenceStore` and `LicenceCrypto` ports).
//!
//! The same protocol as the Rust `clavren-client` crate (`../clavren/crates/clavren-client`); its test vectors
//! (`../clavren/docs/api.md`, "Test vectors") pin this implementation too. Log lines go to the
//! `bounty_board::licence` target.

pub mod base64url;
pub mod checks;
pub mod claims;
pub mod key;
pub mod licence;
pub mod online;
pub mod ports;
mod python_json;
mod python_time;
pub mod state;
pub mod state_json;
pub mod status;
pub mod words;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use base64url::{b64decode, b64encode};
pub use checks::{BACKOFF, CheckedLicence, LONGEST_SLEEP, LicenceChecks, Listener, STOP_TIMEOUT};
pub use claims::{
    CHECK_MESSAGE_VERSION, Claims, NONCE_LENGTH, TokenSignatures, check_message, from_timestamp,
    unverified_claims, verify_token,
};
pub use key::{CROCKFORD, KEY_BODY_LENGTH, KEY_PREFIX, normalize_key};
pub use licence::{
    CHECK_INTERVAL, Licence, LicenceConfig, LicencePorts, NOT_AGAIN, SEEN_SAVE_STEP,
};
pub use online::{DEFAULT_RETRY_AFTER, LicenceCheckFailed};
pub use ports::{
    LicenceCrypto, LicenceServer, LicenceStore, LicenceStoreError, PublicKey, RandomError, Seed,
    ServerAnswer, ServerUnreachable, Signature, TokenError,
};
pub use state::{LicenceState, REDACTED, ROLLBACK_TOLERANCE};
pub use state_json::{StateError, WrittenForms};
pub use status::{LicenceKind, LicenceStatus, Refusal};
pub use words::{LicenceWords, Standing, Tone};

/// The log target of this crate.
const TARGET: &str = "bounty_board::licence";
