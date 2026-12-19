/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.680177
+ Revised: 	2026/12/15 15:10:43.680177
*/

//! python-keyring's layout in the Credential Manager, on a store in memory: where each password goes, where it is
//! read from, what a delete removes, and how a stored secret is decoded.

use super::memory::{MemoryCredentials, utf16le};
use crate::backend::{DeleteError, KeyringBackend};
use crate::win_vault::{WinVaultKeyring, compound_name};
use bounty_board_core::log_capture::logs_at;
use std::sync::Arc;
use tracing::Level;

const SERVICE: &str = "bounty_board";

fn keyring() -> (
    Arc<MemoryCredentials>,
    WinVaultKeyring<Arc<MemoryCredentials>>,
) {
    let store = Arc::new(MemoryCredentials::default());
    (store.clone(), WinVaultKeyring::new(store))
}

fn target(target: &str, user: &str) -> (String, String) {
    (target.to_owned(), user.to_owned())
}

#[test]
fn unit_a_password_is_stored_under_the_service_with_its_name_as_user() {
    let (store, keyring) = keyring();
    keyring
        .set_password(SERVICE, "telegram_token", "123:abc")
        .expect("stored");
    assert_eq!(store.targets(), [target(SERVICE, "telegram_token")]);
    let stored = store.targets.lock().expect("the store")[SERVICE]
        .blob
        .clone();
    assert_eq!(
        stored,
        utf16le("123:abc"),
        "UTF-16LE, no byte-order mark, no NUL"
    );
}

#[test]
fn unit_a_second_name_moves_the_first_to_its_compound_target() {
    let (store, keyring) = keyring();
    keyring
        .set_password(SERVICE, "telegram_token", "t")
        .expect("stored");
    keyring
        .set_password(SERVICE, "tcg_plus_token_1", "p")
        .expect("stored");
    assert_eq!(
        store.targets(),
        [
            target(SERVICE, "tcg_plus_token_1"),
            target("telegram_token@bounty_board", "telegram_token")
        ]
    );
    assert_eq!(
        keyring.get_password(SERVICE, "telegram_token"),
        Ok(Some("t".to_owned()))
    );
    assert_eq!(
        keyring.get_password(SERVICE, "tcg_plus_token_1"),
        Ok(Some("p".to_owned()))
    );
    assert_eq!(keyring.get_password(SERVICE, "smtp_password"), Ok(None));
}

#[test]
fn unit_setting_a_name_again_keeps_the_newest_under_the_service() {
    let (store, keyring) = keyring();
    keyring
        .set_password(SERVICE, "telegram_token", "old")
        .expect("stored");
    keyring
        .set_password(SERVICE, "telegram_token", "new")
        .expect("stored");
    assert_eq!(
        keyring.get_password(SERVICE, "telegram_token"),
        Ok(Some("new".to_owned()))
    );
    assert_eq!(
        store.targets().len(),
        2,
        "python-keyring keeps the old one at the compound target too"
    );
}

#[test]
fn unit_secrets_python_left_at_either_target_are_read() {
    let (store, keyring) = keyring();
    store.put(SERVICE, "tcg_plus_token_7", &utf16le("seven"));
    store.put(
        &compound_name("telegram_token", SERVICE),
        "telegram_token",
        &utf16le("bot"),
    );
    assert_eq!(
        keyring.get_password(SERVICE, "tcg_plus_token_7"),
        Ok(Some("seven".to_owned()))
    );
    assert_eq!(
        keyring.get_password(SERVICE, "telegram_token"),
        Ok(Some("bot".to_owned()))
    );
    assert_eq!(
        keyring.get_password(SERVICE, ""),
        Ok(Some("seven".to_owned())),
        "no name takes the service's"
    );
}

#[test]
fn unit_deleting_removes_every_copy_of_that_name_only() {
    let (store, keyring) = keyring();
    keyring
        .set_password(SERVICE, "telegram_token", "old")
        .expect("stored");
    keyring
        .set_password(SERVICE, "telegram_token", "new")
        .expect("stored");
    store.put(
        &compound_name("smtp_password", SERVICE),
        "smtp_password",
        &utf16le("mail"),
    );
    assert_eq!(keyring.delete_password(SERVICE, "telegram_token"), Ok(()));
    assert_eq!(
        store.targets(),
        [target("smtp_password@bounty_board", "smtp_password")]
    );
    assert_eq!(
        keyring.delete_password(SERVICE, "telegram_token"),
        Err(DeleteError::NotStored)
    );
}

#[test]
fn unit_a_target_holding_another_name_is_left_alone_by_a_delete() {
    let (store, keyring) = keyring();
    store.put(SERVICE, "smtp_password", &utf16le("mail"));
    store.put(
        &compound_name("telegram_token", SERVICE),
        "someone_else",
        &utf16le("x"),
    );
    assert_eq!(
        keyring.delete_password(SERVICE, "telegram_token"),
        Err(DeleteError::NotStored)
    );
    assert_eq!(store.targets().len(), 2);
}

#[test]
fn unit_a_secret_is_read_as_python_decodes_it() {
    let (store, keyring) = keyring();
    let cases: [(&str, Vec<u8>); 3] = [
        ("le_bom", [&[0xFF, 0xFE][..], &utf16le("ñ")].concat()),
        ("be_bom", [0xFE, 0xFF, 0x00, 0xF1].to_vec()),
        ("odd_utf8", b"abc".to_vec()),
    ];
    for (name, blob) in &cases {
        store.put(&compound_name(name, SERVICE), name, blob);
    }
    for name in ["le_bom", "be_bom"] {
        assert_eq!(
            keyring.get_password(SERVICE, name),
            Ok(Some("ñ".to_owned())),
            "{name}"
        );
    }
    let (read, logged) = logs_at(Level::WARN, || keyring.get_password(SERVICE, "odd_utf8"));
    assert_eq!(read, Ok(Some("abc".to_owned())));
    assert!(logged.contains("UTF-8 encoded credential"), "{logged}");
    store.put(SERVICE, "broken", &[0x00, 0xD8]);
    let error = keyring
        .get_password(SERVICE, "broken")
        .expect_err("neither UTF-16 nor UTF-8");
    assert_eq!(error.kind, "UnicodeDecodeError");
}

#[test]
fn unit_a_secret_that_cant_be_moved_aside_is_not_overwritten() {
    let (store, keyring) = keyring();
    store.put(SERVICE, "broken", &[0x00, 0xD8]);
    assert!(
        keyring
            .set_password(SERVICE, "telegram_token", "t")
            .is_err()
    );
    assert_eq!(store.targets(), [target(SERVICE, "broken")]);
}

#[test]
fn unit_store_failures_surface() {
    let (store, keyring) = keyring();
    keyring
        .set_password(SERVICE, "telegram_token", "t")
        .expect("stored");
    *store.fail.lock().expect("the flag") = Some(SERVICE.to_owned());
    assert!(keyring.get_password(SERVICE, "telegram_token").is_err());
    assert!(
        keyring
            .set_password(SERVICE, "telegram_token", "u")
            .is_err()
    );
    assert!(matches!(
        keyring.delete_password(SERVICE, "telegram_token"),
        Err(DeleteError::Failed(_))
    ));
    *store.fail.lock().expect("the flag") = Some("telegram_token@bounty_board".to_owned());
    assert!(
        keyring
            .set_password(SERVICE, "telegram_token", "u")
            .is_err(),
        "the move aside failed"
    );
}

#[test]
fn unit_names_stored_at_once_from_many_threads_all_keep_their_secret() {
    let (_, keyring) = keyring();
    let names: Vec<String> = (0..16).map(|n| format!("tcg_plus_token_{n}")).collect();
    std::thread::scope(|scope| {
        for name in &names {
            let keyring = &keyring;
            scope.spawn(move || keyring.set_password(SERVICE, name, name).expect("stored"));
        }
    });
    for name in &names {
        assert_eq!(
            keyring.get_password(SERVICE, name),
            Ok(Some(name.clone())),
            "{name}"
        );
    }
}
