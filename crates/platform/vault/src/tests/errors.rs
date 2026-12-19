/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.611112
+ Revised: 	2026/12/15 15:55:33.705015
*/

//! Ported from `tests/adapters/test_keyring_vault_errors.py`: a store's own error becomes a vault error and is
//! logged, without the secret.

use crate::backend::{BackendError, DeleteError, KeyringBackend};
use crate::vault::KeyringVault;
use bounty_board_core::log_capture::logs;
use bounty_board_settings::ports::SecretVault;
use std::sync::Arc;

/// Stands for a store that fails with an error of its own (pywintypes.error on Windows).
struct RawFailingKeyring;

fn denied(function: &str) -> BackendError {
    BackendError::new(
        "PywinError",
        format!("(5, '{function}', 'Access is denied.')"),
    )
}

impl KeyringBackend for RawFailingKeyring {
    fn get_password(&self, _: &str, _: &str) -> Result<Option<String>, BackendError> {
        Err(denied("CredRead"))
    }

    fn set_password(&self, _: &str, _: &str, _: &str) -> Result<(), BackendError> {
        Err(denied("CredWrite"))
    }

    fn delete_password(&self, _: &str, _: &str) -> Result<(), DeleteError> {
        Err(denied("CredDelete").into())
    }
}

#[test]
fn regression_a_raw_backend_error_becomes_a_vault_error_and_is_logged() {
    let vault = KeyringVault::new("test-service", Some(Arc::new(RawFailingKeyring)));
    let (errors, logged) = logs(|| {
        [
            vault.get("token").err(),
            vault.set("token", "s3cret").err(),
            vault.set("token", "").err(),
        ]
    });
    for error in errors {
        let error = error.expect("a vault error");
        assert!(error.0.contains("PywinError"), "{error}");
    }
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(lines.len(), 3, "{logged}");
    assert!(
        lines
            .iter()
            .all(|line| line.contains("ERROR") && line.contains("bounty_board::vault")),
        "{logged}"
    );
    assert!(!logged.contains("s3cret"));
}
