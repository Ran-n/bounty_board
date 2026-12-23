/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.027144
+ Revised: 	2026/12/22 02:55:49.140233
*/

//! The ported Python tests of the vault (`tests/adapters/test_keyring_vault.py`,
//! `test_keyring_vault_errors.py`), python-keyring's layout on a store in memory, and the real Credential Manager
//! under scratch service names (never `bounty_board`).

mod errors;
mod layout;
#[cfg(windows)]
mod manager;
mod memory;
#[cfg(windows)]
mod scratch_pc;
mod vault;

use std::sync::atomic::{AtomicU32, Ordering};

/// A service name of this test run's own, so a test never meets the app's (`bounty_board`) or another test's
/// secrets.
pub(crate) fn scratch_service() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!(
        "bounty_board_test_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}
