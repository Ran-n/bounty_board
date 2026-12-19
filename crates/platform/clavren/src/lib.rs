/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.504589
+ Revised: 	2026/12/15 15:10:45.248186
*/

//! Clavren, the licence server (`../clavren`): its HTTPS API ([`HttpLicenceServer`]), its Ed25519 tokens
//! ([`Ed25519Crypto`]) and the licence kept on this computer, protected with Windows DPAPI
//! ([`FileLicenceStore`]). The Ed25519 keys kept as text ([`keys`]) are shared with the release signatures of
//! the 0.x bridge (`tools/release`).
//!
//! Log lines go to the `bounty_board::clavren` target.

mod crypto;
mod dpapi;
pub mod keys;
mod server;
mod store;

pub use crypto::{Ed25519Crypto, TRUSTED_KEYS};
pub use dpapi::DpapiProtector;
pub use server::{HttpLicenceServer, LICENCE_SERVER, LOCAL_HOSTS, NotHttps, TIMEOUT};
pub use store::{FileLicenceStore, NeedsWindows, Transform};

/// The log target of this crate.
const TARGET: &str = "bounty_board::clavren";

#[cfg(test)]
mod tests;
