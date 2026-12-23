/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.380893
+ Revised: 	2026/12/15 15:55:33.595394
*/

//! The secret vault on Windows Credential Manager, with the Python app's service and entry names (service
//! `bounty_board`; entries `telegram_token`, `smtp_password`, `tcg_plus_token_<player>`, … as `model/settings`
//! names them), so 0.x secrets carry over.
//!
//! The Python app stored them through python-keyring's `WinVaultKeyring`: generic credentials (persisted for the
//! enterprise, the secret as UTF-16LE) under the target `bounty_board` with the entry's name as user name, the
//! entry stored before it moved to the target `<name>@bounty_board`. [`WinVaultKeyring`] keeps that layout
//! exactly, reading and writing both apps' entries. keyring-rs can't: its entries are `<name>.bounty_board`, and
//! naming the target explicitly writes an empty user name, or keeps the old one on an overwrite. So the
//! Credential Manager is called directly ([`CredentialManager`]).
//!
//! Log lines go to the `bounty_board::vault` target; no secret is ever logged.

mod backend;
mod credentials;
mod vault;
mod win_vault;

pub use backend::{BackendError, DeleteError, KeyringBackend};
#[cfg(windows)]
pub use credentials::{COMMENT, CredentialManager, PERSIST};
pub use credentials::{Credential, Credentials};
pub use vault::{KeyringVault, NoKeyring, SERVICE, keyring_choice, native_backend};
pub use win_vault::{WinVaultKeyring, compound_name};

/// The log target of this crate.
const TARGET: &str = "bounty_board::vault";

#[cfg(test)]
mod tests;
