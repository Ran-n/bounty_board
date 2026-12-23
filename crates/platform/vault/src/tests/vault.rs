/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.934663
+ Revised: 	2026/12/15 15:55:33.669128
*/

//! Ported from `tests/adapters/test_keyring_vault.py`: secrets stored, read and cleared through a credential
//! store, and its errors surfaced.

use super::memory::MemoryKeyring;
use crate::backend::KeyringBackend;
use crate::vault::{KeyringVault, NoKeyring, native_backend, native_backend_for};
use bounty_board_settings::ports::SecretVault;
use std::any::Any;
use std::sync::Arc;

/// Keyring's choice set to `backend`, as the Python fixture's `keyring.set_keyring` does.
fn keyring_set_to(backend: &Arc<MemoryKeyring>) -> crate::vault::Choice {
    let chosen: Arc<dyn KeyringBackend> = backend.clone();
    Arc::new(move || chosen.clone())
}

fn stored(entries: &[(&str, &str, &str)]) -> Vec<((String, String), String)> {
    entries
        .iter()
        .map(|(service, name, secret)| {
            (
                ((*service).to_owned(), (*name).to_owned()),
                (*secret).to_owned(),
            )
        })
        .collect()
}

#[test]
fn test_set_get_clear() {
    let backend = Arc::new(MemoryKeyring::default());
    let vault = KeyringVault::choosing("test-service", None, keyring_set_to(&backend));
    assert_eq!(vault.get("token").as_deref(), Ok(""));
    vault.set("token", "s3cret").expect("stored");
    assert_eq!(vault.get("token").as_deref(), Ok("s3cret"));
    assert_eq!(
        backend.stored(),
        stored(&[("test-service", "token", "s3cret")])
    );
    vault.set("token", "").expect("cleared");
    assert_eq!(vault.get("token").as_deref(), Ok(""));
}

#[test]
fn test_clearing_missing_secret_is_fine() {
    let backend = Arc::new(MemoryKeyring::default());
    let vault = KeyringVault::choosing("test-service", None, keyring_set_to(&backend));
    assert_eq!(vault.set("never-set", ""), Ok(()));
}

#[test]
fn test_backend_errors_surface() {
    let backend = Arc::new(MemoryKeyring::default());
    *backend.broken.lock().expect("the flag") = true;
    let vault = KeyringVault::choosing("test-service", None, keyring_set_to(&backend));
    assert!(vault.get("token").is_err());
    assert!(vault.set("token", "x").is_err());
}

#[test]
fn test_a_given_backend_is_used_instead_of_keyrings_choice() {
    let backend = Arc::new(MemoryKeyring::default());
    let given = Arc::new(MemoryKeyring::default());
    let vault = KeyringVault::choosing(
        "test-service",
        Some(given.clone()),
        keyring_set_to(&backend),
    );
    vault.set("token", "s3cret").expect("stored");
    assert_eq!(vault.get("token").as_deref(), Ok("s3cret"));
    assert_eq!(
        given.stored(),
        stored(&[("test-service", "token", "s3cret")])
    );
    assert_eq!(backend.stored(), stored(&[]));
}

#[test]
fn test_the_native_backend_is_the_windows_credential_manager() {
    #[cfg(windows)]
    {
        let native: Arc<dyn Any + Send + Sync> =
            native_backend_for("windows").expect("Windows has one");
        type Manager = crate::win_vault::WinVaultKeyring<crate::credentials::CredentialManager>;
        assert!(
            native.downcast::<Manager>().is_ok(),
            "not a WinVaultKeyring"
        );
    }
    assert!(native_backend_for("linux").is_none());
    assert_eq!(native_backend().is_some(), cfg!(windows));
}

#[test]
fn unit_without_a_store_every_use_fails_as_keyring_says() {
    let none: crate::vault::Choice = Arc::new(|| Arc::new(NoKeyring));
    let vault = KeyringVault::choosing("test-service", None, none);
    for error in [
        vault.get("token").err(),
        vault.set("token", "x").err(),
        vault.set("token", "").err(),
    ] {
        let error = error.expect("refused");
        assert!(
            error
                .0
                .starts_with("NoKeyringError: No recommended backend was available."),
            "{error}"
        );
    }
}
