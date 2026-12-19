/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.860848
+ Revised: 	2026/12/15 15:10:43.860848
*/

//! Stores in memory: a keyring (python-keyring's `KeyringBackend`) and generic credentials by target.

use crate::backend::{BackendError, DeleteError, KeyringBackend};
use crate::credentials::{Credential, Credentials};
use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Passwords by (service, user name); `broken` refuses every read and write.
#[derive(Default)]
pub(super) struct MemoryKeyring {
    pub(super) store: Mutex<BTreeMap<(String, String), String>>,
    pub(super) broken: Mutex<bool>,
}

impl MemoryKeyring {
    pub(super) fn stored(&self) -> Vec<((String, String), String)> {
        locked(&self.store).clone().into_iter().collect()
    }

    fn refuse(&self) -> Result<(), BackendError> {
        if *locked(&self.broken) {
            return Err(BackendError::new("KeyringError", "locked"));
        }
        Ok(())
    }
}

impl KeyringBackend for MemoryKeyring {
    fn get_password(&self, service: &str, username: &str) -> Result<Option<String>, BackendError> {
        self.refuse()?;
        Ok(locked(&self.store)
            .get(&(service.to_owned(), username.to_owned()))
            .cloned())
    }

    fn set_password(
        &self,
        service: &str,
        username: &str,
        password: &str,
    ) -> Result<(), BackendError> {
        self.refuse()?;
        locked(&self.store).insert(
            (service.to_owned(), username.to_owned()),
            password.to_owned(),
        );
        Ok(())
    }

    fn delete_password(&self, service: &str, username: &str) -> Result<(), DeleteError> {
        let removed = locked(&self.store).remove(&(service.to_owned(), username.to_owned()));
        removed.map(|_| ()).ok_or(DeleteError::NotStored)
    }
}

/// Generic credentials by target, as the Credential Manager keeps them; `fail` names a target whose every
/// operation fails.
#[derive(Default)]
pub(super) struct MemoryCredentials {
    pub(super) targets: Mutex<BTreeMap<String, Credential>>,
    pub(super) fail: Mutex<Option<String>>,
}

impl MemoryCredentials {
    pub(super) fn put(&self, target: &str, user_name: &str, blob: &[u8]) {
        let credential = Credential {
            user_name: user_name.to_owned(),
            blob: blob.to_vec(),
        };
        locked(&self.targets).insert(target.to_owned(), credential);
    }

    pub(super) fn targets(&self) -> Vec<(String, String)> {
        locked(&self.targets)
            .iter()
            .map(|(target, found)| (target.clone(), found.user_name.clone()))
            .collect()
    }

    fn refuse(&self, target: &str, function: &str) -> Result<(), BackendError> {
        if locked(&self.fail).as_deref() == Some(target) {
            return Err(BackendError::new(
                "error",
                format!("(5, '{function}', 'Access is denied.')"),
            ));
        }
        Ok(())
    }
}

impl Credentials for MemoryCredentials {
    fn read(&self, target: &str) -> Result<Option<Credential>, BackendError> {
        self.refuse(target, "CredRead")?;
        Ok(locked(&self.targets).get(target).cloned())
    }

    fn write(&self, target: &str, credential: &Credential) -> Result<(), BackendError> {
        self.refuse(target, "CredWrite")?;
        locked(&self.targets).insert(target.to_owned(), credential.clone());
        Ok(())
    }

    fn delete(&self, target: &str) -> Result<(), BackendError> {
        self.refuse(target, "CredDelete")?;
        locked(&self.targets).remove(target);
        Ok(())
    }
}

/// UTF-16LE, as both apps store a secret.
pub(super) fn utf16le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}
