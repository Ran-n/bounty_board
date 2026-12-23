/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.102390
+ Revised: 	2026/12/15 15:55:33.518355
*/

//! [`SecretVault`] backed by the OS credential store (Windows Credential Manager).
//!
//! As in the Python app, a vault given no store uses the one keyring would choose, asked on each use
//! ([`keyring_choice`]): the Credential Manager on Windows. python-keyring also finds the macOS Keychain or the
//! Secret Service elsewhere; this port has none of those, so off Windows the choice is a store that refuses
//! every use, as python-keyring's does when it finds none (`fail.Keyring`).

use crate::TARGET;
use crate::backend::{BackendError, DeleteError, KeyringBackend};
use bounty_board_core::SecretVaultError;
use bounty_board_settings::ports::SecretVault;
use std::sync::Arc;

/// The service every Bounty Board secret is stored under.
pub const SERVICE: &str = "bounty_board";

/// The OS credential store: Windows Credential Manager on Windows; `None` elsewhere, so keyring's choice is used.
pub fn native_backend() -> Option<Arc<dyn KeyringBackend>> {
    native_backend_for(std::env::consts::OS)
}

/// The credential store of the OS named `os` (as `std::env::consts::OS` names them), when this build has it.
pub(crate) fn native_backend_for(os: &str) -> Option<Arc<dyn KeyringBackend>> {
    if os != "windows" {
        return None;
    }
    #[cfg(windows)]
    {
        let manager = crate::credentials::CredentialManager;
        Some(Arc::new(crate::win_vault::WinVaultKeyring::new(manager)))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// The store keyring chooses when none is given: the OS's, or [`NoKeyring`] where this port has none.
pub fn keyring_choice() -> Arc<dyn KeyringBackend> {
    native_backend().unwrap_or_else(|| Arc::new(NoKeyring))
}

/// python-keyring's `fail.Keyring`: no store was found, so every use fails, saying so.
pub struct NoKeyring;

impl NoKeyring {
    fn refuse() -> BackendError {
        BackendError::new(
            "NoKeyringError",
            "No recommended backend was available. Install a recommended 3rd party backend package; or, install \
             the keyrings.alt package if you want to use the non-recommended backends. See \
             https://pypi.org/project/keyring for details.",
        )
    }
}

impl KeyringBackend for NoKeyring {
    fn get_password(&self, _: &str, _: &str) -> Result<Option<String>, BackendError> {
        Err(Self::refuse())
    }

    fn set_password(&self, _: &str, _: &str, _: &str) -> Result<(), BackendError> {
        Err(Self::refuse())
    }

    fn delete_password(&self, _: &str, _: &str) -> Result<(), DeleteError> {
        Err(DeleteError::Failed(Self::refuse()))
    }
}

/// Which store keyring would choose (a seam, so the tests can stand in for keyring's choice).
pub(crate) type Choice = Arc<dyn Fn() -> Arc<dyn KeyringBackend> + Send + Sync>;

/// The secrets of `service` in a credential store.
#[derive(Clone)]
pub struct KeyringVault {
    service: String,
    backend: Option<Arc<dyn KeyringBackend>>,
    choice: Choice,
}

impl KeyringVault {
    /// The secrets of `service` in `backend`, or with `None` in the store keyring chooses on each use.
    pub fn new(service: &str, backend: Option<Arc<dyn KeyringBackend>>) -> Self {
        Self::choosing(service, backend, Arc::new(keyring_choice))
    }

    /// As [`new`](Self::new), with `choice` standing in for keyring's.
    pub(crate) fn choosing(
        service: &str,
        backend: Option<Arc<dyn KeyringBackend>>,
        choice: Choice,
    ) -> Self {
        Self {
            service: service.to_owned(),
            backend,
            choice,
        }
    }

    fn store(&self) -> Arc<dyn KeyringBackend> {
        self.backend.clone().unwrap_or_else(|| (self.choice)())
    }
}

impl SecretVault for KeyringVault {
    fn get(&self, name: &str) -> Result<String, SecretVaultError> {
        match self.store().get_password(&self.service, name) {
            Ok(secret) => Ok(secret.unwrap_or_default()),
            Err(error) => {
                tracing::error!(target: TARGET, "reading secret {name} failed: {error}");
                Err(SecretVaultError(error.to_string()))
            }
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), SecretVaultError> {
        let store = self.store();
        let outcome = if value.is_empty() {
            store.delete_password(&self.service, name)
        } else {
            store
                .set_password(&self.service, name, value)
                .map_err(DeleteError::Failed)
        };
        match outcome {
            Ok(()) => {}
            Err(DeleteError::NotStored) => {
                tracing::debug!(target: TARGET, "secret {name} was not stored; nothing to clear");
            }
            Err(DeleteError::Failed(error)) => {
                tracing::error!(target: TARGET, "writing secret {name} failed: {error}");
                return Err(SecretVaultError(error.to_string()));
            }
        }
        let done = if value.is_empty() {
            "cleared"
        } else {
            "stored"
        };
        tracing::info!(target: TARGET, "secret {name} {done}");
        Ok(())
    }
}
