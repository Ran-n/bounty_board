/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 02:55:49.112577
+ Revised: 	2026/12/22 10:53:43.527985
*/

//! A scratch PC's credentials are its own: the service it names is written to the real Credential Manager, and dropping
//! the scratch PC erases them, so a test leaves no credential behind and never meets the app's `bounty_board`.

use crate::{backend::KeyringBackend, credentials::CredentialManager, win_vault::WinVaultKeyring};
use bounty_board_windows::{ScratchPc, credential_calls};
use std::{thread, time::Duration};

#[test]
#[cfg(windows)]
fn test_a_scratch_pc_erases_its_credentials_when_dropped() {
    let service = {
        let pc = ScratchPc::new();
        let keyring = WinVaultKeyring::new(CredentialManager);
        keyring
            .set_password(&pc.service(), "telegram_token", "123:abc")
            .expect("stored on the scratch PC");
        pc.service()
    };
    let keyring = WinVaultKeyring::new(CredentialManager);
    assert_eq!(
        keyring
            .get_password(&service, "telegram_token")
            .expect("the store answers"),
        None,
        "the scratch PC's credential was left behind"
    );
}

/// While another thread called the Credential Manager, a scratch PC's deletes were lost beside the vault's own calls (a
/// GitHub runner, 2026-12-22): both take the process's one lock, so neither calls Windows while the turn is another's.
#[test]
#[cfg(windows)]
fn regression_the_scratch_pc_and_the_credential_manager_wait_for_the_same_turn() {
    let keyring = || WinVaultKeyring::new(CredentialManager);
    let pc = ScratchPc::new();
    let service = pc.service();
    let turn = credential_calls::one_at_a_time();
    let asked = service.clone();
    let writing =
        thread::spawn(move || keyring().set_password(&asked, "telegram_token", "123:abc"));
    assert_waits(&writing, "the vault's write");
    drop(turn);
    writing.join().expect("the write ends").expect("stored");
    let turn = credential_calls::one_at_a_time();
    let erasing = thread::spawn(move || drop(pc));
    assert_waits(&erasing, "the scratch PC's erase");
    drop(turn);
    erasing.join().expect("the scratch PC is erased");
    let left = keyring().get_password(&service, "telegram_token");
    assert_eq!(left.expect("the store answers"), None);
}

/// `call` is still waiting a while after it started: the turn it needs is held.
fn assert_waits<T>(call: &thread::JoinHandle<T>, what: &str) {
    thread::sleep(Duration::from_millis(200));
    assert!(
        !call.is_finished(),
        "{what} went to Windows while another held the turn"
    );
}
