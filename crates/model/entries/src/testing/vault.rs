/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.647587
+ Revised: 	2026/12/16 03:56:12.999757
*/

//! A credential store whose reads a test can intercept (the Python tests' `monkeypatch.setattr(vault, "get", …)`).

use super::locked;
use bounty_board_settings::testing::FakeVault;
use bounty_board_settings::{SecretVault, SecretVaultError};
use std::sync::{Arc, Mutex};

/// Answers a read in place of the vault (`None`: the vault answers).
pub type GetHook =
    Arc<dyn Fn(&str, &FakeVault) -> Option<Result<String, SecretVaultError>> + Send + Sync>;

/// [`FakeVault`] with a hook on every read.
#[derive(Default)]
pub struct HookedVault {
    pub inner: FakeVault,
    pub get_hook: Mutex<Option<GetHook>>,
}

impl HookedVault {
    pub fn hook(&self, hook: Option<GetHook>) {
        *locked(&self.get_hook) = hook;
    }

    /// Every secret kept.
    pub fn values(&self) -> std::collections::BTreeMap<String, String> {
        locked(&self.inner.secrets).clone()
    }
}

impl SecretVault for HookedVault {
    fn get(&self, name: &str) -> Result<String, SecretVaultError> {
        let hook = locked(&self.get_hook).clone();
        match hook.and_then(|hook| hook(name, &self.inner)) {
            Some(answer) => answer,
            None => self.inner.get(name),
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), SecretVaultError> {
        self.inner.set(name, value)
    }
}
