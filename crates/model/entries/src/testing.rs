/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.699660
+ Revised: 	2026/12/16 04:26:14.193218
*/

//! In-memory fakes of this crate's ports (`tests/fakes.py`'s part for the entries), for the tests of this crate and
//! the crates above it (feature `test-support`): TCG+ with two accounts, the TCG+ window, the arms and rules in
//! memory with a transaction over them, an alert sink a test can break and a credential store a test can intercept.

mod memory;
mod sink;
mod tcg_plus;
mod vault;
mod window;

pub use memory::{BeginHook, EntriesState, EntriesUow, EntriesWork, MemoryArms, MemoryRules};
pub use sink::BreakableSink;
pub use tcg_plus::{CheckHook, FakeTcgPlusApi, RegisterHook, TcgPlusState};
pub use vault::{GetHook, HookedVault};
pub use window::{FakeSignInWindow, WindowState};

use std::sync::{Mutex, MutexGuard, PoisonError};

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
