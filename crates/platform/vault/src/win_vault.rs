/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.182899
+ Revised: 	2026/12/15 15:55:33.631731
*/

//! python-keyring's `WinVaultKeyring`: one password per user name of a service, on a store that keeps one
//! credential per target.
//!
//! A password is stored under the service's name unless another user name is there already, which is first moved
//! to the compound target `<user name>@<service>`; reading looks at the service's target, then at the compound one.
//! Secrets are UTF-16LE; one stored as UTF-8 by another program is read too.

use crate::TARGET;
use crate::backend::{BackendError, DeleteError, KeyringBackend};
use crate::credentials::{Credential, Credentials};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The target a user name's password moves to when another one holds the service's target.
pub fn compound_name(username: &str, service: &str) -> String {
    format!("{username}@{service}")
}

/// Passwords by service and user name, as python-keyring keeps them in the Credential Manager.
///
/// Each operation is whole: two names stored at once from two threads would otherwise both find the service's
/// target free, and the second would overwrite the first.
pub struct WinVaultKeyring<C> {
    credentials: C,
    operation: Mutex<()>,
}

impl<C: Credentials> WinVaultKeyring<C> {
    pub fn new(credentials: C) -> Self {
        Self {
            credentials,
            operation: Mutex::new(()),
        }
    }

    fn whole(&self) -> MutexGuard<'_, ()> {
        self.operation
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn resolve(&self, service: &str, username: &str) -> Result<Option<Credential>, BackendError> {
        match self.credentials.read(service)? {
            Some(found) if username.is_empty() || found.user_name == username => Ok(Some(found)),
            _ => self.credentials.read(&compound_name(username, service)),
        }
    }
}

/// The secret as Python reads a credential: UTF-16 (a byte-order mark obeyed, little-endian without one), else
/// UTF-8.
fn decode(blob: &[u8]) -> Result<String, BackendError> {
    utf16(blob).map_or_else(
        || {
            let text = String::from_utf8(blob.to_vec())
                .map_err(|error| BackendError::new("UnicodeDecodeError", error.to_string()))?;
            tracing::warn!(target: TARGET, "Retrieved a UTF-8 encoded credential. Please be aware that this library only writes credentials in UTF-16.");
            Ok(text)
        },
        Ok,
    )
}

fn utf16(blob: &[u8]) -> Option<String> {
    if !blob.len().is_multiple_of(2) {
        return None;
    }
    let (big_endian, body) = match blob {
        [0xFF, 0xFE, rest @ ..] => (false, rest),
        [0xFE, 0xFF, rest @ ..] => (true, rest),
        _ => (false, blob),
    };
    let units = body.chunks_exact(2).map(|pair| {
        let pair = [pair[0], pair[1]];
        if big_endian {
            u16::from_be_bytes(pair)
        } else {
            u16::from_le_bytes(pair)
        }
    });
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .ok()
}

/// The secret as it is stored: UTF-16LE, no byte-order mark, no NUL.
fn encode(secret: &str) -> Vec<u8> {
    secret.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

impl<C: Credentials + 'static> KeyringBackend for WinVaultKeyring<C> {
    fn get_password(&self, service: &str, username: &str) -> Result<Option<String>, BackendError> {
        let _whole = self.whole();
        self.resolve(service, username)?
            .map(|found| decode(&found.blob))
            .transpose()
    }

    fn set_password(
        &self,
        service: &str,
        username: &str,
        password: &str,
    ) -> Result<(), BackendError> {
        let _whole = self.whole();
        if let Some(existing) = self.credentials.read(service)? {
            // resave the existing password using a compound target
            let moved = Credential {
                blob: encode(&decode(&existing.blob)?),
                ..existing
            };
            self.credentials
                .write(&compound_name(&moved.user_name, service), &moved)?;
        }
        let credential = Credential {
            user_name: username.to_owned(),
            blob: encode(password),
        };
        self.credentials.write(service, &credential)
    }

    fn delete_password(&self, service: &str, username: &str) -> Result<(), DeleteError> {
        let _whole = self.whole();
        let mut deleted = false;
        for target in [service.to_owned(), compound_name(username, service)] {
            let existing = self.credentials.read(&target)?;
            if existing.is_some_and(|found| found.user_name == username) {
                deleted = true;
                self.credentials.delete(&target)?;
            }
        }
        if deleted {
            Ok(())
        } else {
            Err(DeleteError::NotStored)
        }
    }
}
