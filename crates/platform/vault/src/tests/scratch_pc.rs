/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 02:55:49.112577
+ Revised: 	2026/12/22 03:11:15.325596
*/

//! A scratch PC's credentials are its own: the service it names is written to the real Credential Manager, and dropping
//! the scratch PC erases them, so a test leaves no credential behind and never meets the app's `bounty_board`.

use crate::{backend::KeyringBackend, credentials::CredentialManager, win_vault::WinVaultKeyring};
use bounty_board_windows::ScratchPc;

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
