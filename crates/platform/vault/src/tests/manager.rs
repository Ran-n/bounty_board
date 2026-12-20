/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.765475
+ Revised: 	2026/12/20 01:59:01.708641
*/

//! The real Windows Credential Manager, under scratch service names (never the app's `bounty_board`), each test's
//! credentials deleted when it ends, passed or failed.

use super::memory::utf16le;
use super::scratch_service;
use crate::backend::KeyringBackend;
use crate::credentials::{Credential, CredentialManager, Credentials, worded};
use crate::vault::KeyringVault;
use crate::win_vault::{WinVaultKeyring, compound_name};
use bounty_board_settings::ports::SecretVault;

/// A scratch service whose credentials (under the names given) are deleted on drop.
struct Scratch {
    service: String,
    names: Vec<&'static str>,
}

impl Scratch {
    fn new(names: &[&'static str]) -> Self {
        Self {
            service: scratch_service(),
            names: names.to_vec(),
        }
    }

    fn read(&self, target: &str) -> Option<Credential> {
        CredentialManager
            .read(target)
            .expect("the Credential Manager reads")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let targets = self
            .names
            .iter()
            .map(|name| compound_name(name, &self.service));
        for target in targets.chain(std::iter::once(self.service.clone())) {
            if let Err(error) = CredentialManager.delete(&target) {
                eprintln!("left behind {target}: {error}");
            }
        }
    }
}

/// Two names stored through python-keyring's layout under `scratch`'s service.
fn two_stored(scratch: &Scratch) -> WinVaultKeyring<CredentialManager> {
    let keyring = WinVaultKeyring::new(CredentialManager);
    keyring
        .set_password(&scratch.service, "telegram_token", "123:abc")
        .expect("stored");
    keyring
        .set_password(&scratch.service, "tcg_plus_token_1", "jwt.ñ.x")
        .expect("stored");
    keyring
}

#[test]
fn unit_the_credential_manager_keeps_pythons_layout() {
    let scratch = Scratch::new(&["telegram_token", "tcg_plus_token_1"]);
    two_stored(&scratch);
    let at_service = scratch.read(&scratch.service);
    let newest = Credential {
        user_name: "tcg_plus_token_1".to_owned(),
        blob: utf16le("jwt.ñ.x"),
    };
    assert_eq!(at_service, Some(newest));
    let moved = scratch.read(&compound_name("telegram_token", &scratch.service));
    let first = Credential {
        user_name: "telegram_token".to_owned(),
        blob: utf16le("123:abc"),
    };
    assert_eq!(moved, Some(first));
}

#[test]
fn unit_the_credential_manager_reads_and_deletes_by_name() {
    let scratch = Scratch::new(&["telegram_token", "tcg_plus_token_1"]);
    let keyring = two_stored(&scratch);
    let service = &scratch.service;
    assert_eq!(
        keyring.get_password(service, "telegram_token"),
        Ok(Some("123:abc".to_owned()))
    );
    assert_eq!(keyring.delete_password(service, "telegram_token"), Ok(()));
    assert_eq!(keyring.get_password(service, "telegram_token"), Ok(None));
    assert_eq!(
        keyring.get_password(service, "tcg_plus_token_1"),
        Ok(Some("jwt.ñ.x".to_owned()))
    );
}

#[test]
fn unit_secrets_python_keyring_wrote_are_read() {
    let scratch = Scratch::new(&["smtp_password", "telegram_token"]);
    let python = |target: &str, user: &str, secret: &str| {
        let credential = Credential {
            user_name: user.to_owned(),
            blob: utf16le(secret),
        };
        CredentialManager
            .write(target, &credential)
            .expect("written");
    };
    python(&scratch.service, "smtp_password", "mail");
    python(
        &compound_name("telegram_token", &scratch.service),
        "telegram_token",
        "bot",
    );
    // no store given: keyring's choice, the Credential Manager
    let vault = KeyringVault::new(&scratch.service, None);
    assert_eq!(vault.get("smtp_password").as_deref(), Ok("mail"));
    assert_eq!(vault.get("telegram_token").as_deref(), Ok("bot"));
    vault.set("telegram_token", "").expect("cleared");
    assert_eq!(vault.get("telegram_token").as_deref(), Ok(""));
    vault.set("smtp_password", "").expect("cleared");
    assert_eq!(scratch.read(&scratch.service), None);
}

#[test]
fn unit_an_empty_secret_is_stored_empty() {
    let scratch = Scratch::new(&["empty"]);
    let credential = Credential {
        user_name: "empty".to_owned(),
        blob: Vec::new(),
    };
    CredentialManager
        .write(&scratch.service, &credential)
        .expect("written");
    assert_eq!(scratch.read(&scratch.service), Some(credential));
}

#[test]
fn unit_a_target_windows_refuses_is_an_error_not_missing() {
    let too_long = "x".repeat(40_000);
    let credential = Credential {
        user_name: "u".to_owned(),
        blob: utf16le("s"),
    };
    let errors = [
        CredentialManager.read(&too_long).expect_err("refused"),
        CredentialManager
            .write(&too_long, &credential)
            .expect_err("refused"),
        CredentialManager.delete(&too_long).expect_err("refused"),
    ];
    for (error, function) in errors.iter().zip(["CredRead", "CredWrite", "CredDelete"]) {
        assert_eq!(error.kind, "error");
        assert!(error.detail.contains(&format!("'{function}'")), "{error}");
        assert!(
            !error.detail.starts_with("(1168,"),
            "not \"not found\": {error}"
        );
    }
}

/// French Windows' text holds an apostrophe, which Python's `repr` puts in double quotes.
#[test]
fn regression_a_windows_message_is_quoted_as_python_quotes_it() {
    for (message, detail) in [
        ("Access is denied.", "(5, 'CredRead', 'Access is denied.')"),
        (
            "L'accès est refusé.",
            "(5, 'CredRead', \"L'accès est refusé.\")",
        ),
    ] {
        assert_eq!(worded("CredRead", 5, message).detail, detail);
    }
}

#[test]
fn unit_a_credential_without_a_user_name_reads_as_none() {
    let scratch = Scratch::new(&[]);
    let credential = Credential {
        user_name: String::new(),
        blob: utf16le("s"),
    };
    CredentialManager
        .write(&scratch.service, &credential)
        .expect("written");
    assert_eq!(scratch.read(&scratch.service), Some(credential));
}
