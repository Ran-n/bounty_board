/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 10:53:06.201033
+ Revised: 	2026/12/22 10:53:06.201033
*/

//! One call to the Windows Credential Manager at a time in the whole process. Called at once from several threads of
//! one process, writes and deletes were seen lost (2026-12-15, the vault's tests run 40 times: 4 failed and 33
//! credentials were left behind; one at a time, none in 30 runs; why Windows loses them is not established). Every
//! caller takes this one lock: the vault's `CredentialManager` and a [`crate::ScratchPc`] erasing its credentials,
//! whose unguarded deletes beside the vault's tests were lost on a GitHub runner (2026-12-22).

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The turn of one Credential Manager call (or of a few that belong together, such as a listing and its deletes):
/// held until it is dropped.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static CALLS: Mutex<()> = Mutex::new(());
    CALLS.lock().unwrap_or_else(PoisonError::into_inner)
}
