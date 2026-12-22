/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 02:54:12.231668
+ Revised: 	2026/12/22 10:53:43.660300
*/

//! A scratch PC for one person's run under test: the places a run writes to under the user's account are its own. A
//! run is started with [`bounty_board_core::SCRATCH_PC_ENV`] set to the run's name (`Launch::person` in the harness),
//! and the app then keeps its registry, its credential service and its toasts' identity under this run's names (the
//! app's side is `composition::real`, which names the same places from the same constants). Dropping the guard deletes
//! what the run left under `HKCU\Software\BountyBoardTests\<run>` and every credential of its service, and fails the
//! test if that could not be done.

use bounty_board_core::{SCRATCH_REGISTRY_ROOT, SCRATCH_SERVICE_PREFIX};
use std::{
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

/// The Run key a scratch PC makes, so the app's logon entry has a key to be written in.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// One person's scratch PC, its names unique to the run and everything under them deleted when dropped.
pub struct ScratchPc {
    run: String,
}

impl ScratchPc {
    /// A new scratch PC, named by this process, the time and a counter, so no two runs share a name. Its registry base
    /// is made at once, with the start-at-logon key in it, so the shared root is never empty while the run lives.
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos());
        let run = format!(
            "{}-{nanos}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let pc = Self { run };
        pc.make_base();
        pc
    }

    /// Makes the registry base and its `Run` key. The key is forgotten rather than dropped: the `ScratchKey` drop would
    /// delete the base again, and this PC's own drop is what deletes it.
    #[cfg(windows)]
    fn make_base(&self) {
        use crate::registry::{Hive, ScratchKey};
        let base = ScratchKey {
            base: self.registry_base(),
        };
        base.create(Hive::CurrentUser, RUN_KEY)
            .expect("the scratch PC's registry is made");
        std::mem::forget(base);
    }

    #[cfg(not(windows))]
    fn make_base(&self) {}

    /// The run's name, as the app's switch takes it.
    pub fn run(&self) -> &str {
        &self.run
    }

    /// The registry base under `HKEY_CURRENT_USER` (`Software\BountyBoardTests\<run>`), which the app's registry
    /// stands in for both hives under.
    pub fn registry_base(&self) -> String {
        format!(r"{SCRATCH_REGISTRY_ROOT}\{}", self.run)
    }

    /// The credential service of the run (`bounty_board-test-<run>`), never the app's `bounty_board`.
    pub fn service(&self) -> String {
        format!("{SCRATCH_SERVICE_PREFIX}{}", self.run)
    }
}

impl Default for ScratchPc {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ScratchPc {
    fn drop(&mut self) {
        let mut failures = Vec::new();
        if let Err(error) = erase_registry(&self.registry_base()) {
            failures.push(format!("the registry: {error}"));
        }
        if let Err(error) = erase_credentials(&self.service()) {
            failures.push(format!("the credentials of {}: {error}", self.service()));
        }
        if failures.is_empty() {
            return;
        }
        let said = failures.join("; ");
        if std::thread::panicking() {
            eprintln!("the scratch PC {} was not cleaned up: {said}", self.run);
        } else {
            panic!("the scratch PC {} was not cleaned up: {said}", self.run);
        }
    }
}

#[cfg(windows)]
use win::{erase_credentials, erase_registry};

#[cfg(not(windows))]
fn erase_registry(_base: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
fn erase_credentials(_service: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
mod win {
    use bounty_board_core::SCRATCH_REGISTRY_ROOT;
    use std::{ffi::c_void, ptr};
    use windows_sys::Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NOT_FOUND, ERROR_SUCCESS, GetLastError},
        Security::Credentials::{
            CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredEnumerateW, CredFree,
        },
        System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyW, RegDeleteTreeW},
    };

    /// `text` as a NUL-ended UTF-16 string.
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// Deletes the key `base` under the user's hive with all it holds, then its parent (the shared root) when that is
    /// empty; a key that is already gone is not an error.
    pub fn erase_registry(base: &str) -> Result<(), String> {
        let path = wide(base);
        // SAFETY: a NUL-ended path under the user's own hive, deleted with everything under it and nothing else.
        let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()) };
        if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
            return Err(format!("{base} could not be deleted: error {status}"));
        }
        // SAFETY: the same, for the shared root, which fails (and is meant to) while another run's key is in it.
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(SCRATCH_REGISTRY_ROOT).as_ptr()) };
        Ok(())
    }

    /// Deletes every generic credential whose target is `service` or ends in `@service` (python-keyring's compound
    /// name); nothing else in the user's store is touched.
    pub fn erase_credentials(service: &str) -> Result<(), String> {
        // The listing and its deletes in one turn, so no other thread's call to the Credential Manager is lost.
        let _turn = crate::credential_calls::one_at_a_time();
        let (mut count, mut list) = (0_u32, ptr::null_mut());
        // SAFETY: no filter; `count` and `list` are valid places for the answer, freed below.
        if unsafe { CredEnumerateW(ptr::null(), 0, &raw mut count, &raw mut list) } == 0 {
            // SAFETY: read right after the failed call.
            return match unsafe { GetLastError() } {
                ERROR_NOT_FOUND => Ok(()),
                code => Err(format!("CredEnumerate failed: error {code}")),
            };
        }
        let targets: Vec<String> = (0..count as usize)
            // SAFETY: `list` holds `count` pointers Windows allocated, each to a credential read-only here.
            .map(|index| unsafe { target_of(*list.add(index)) })
            .filter(|target| is_ours(target, service))
            .collect();
        // SAFETY: the list Windows allocated, freed once.
        unsafe { CredFree(list.cast::<c_void>()) };
        targets.iter().try_for_each(|target| delete(target))
    }

    /// The target name of `credential`.
    ///
    /// # Safety
    /// `credential` must point to a credential Windows returned, still allocated.
    unsafe fn target_of(credential: *const CREDENTIALW) -> String {
        // SAFETY: as the contract says; the target is a NUL-ended string.
        let target = unsafe { (*credential).TargetName };
        let mut length = 0;
        // SAFETY: walks the NUL-ended string up to its terminator.
        while unsafe { *target.add(length) } != 0 {
            length += 1;
        }
        // SAFETY: `length` units of the string, read above.
        let units = unsafe { std::slice::from_raw_parts(target, length) };
        String::from_utf16_lossy(units)
    }

    fn is_ours(target: &str, service: &str) -> bool {
        target == service || target.ends_with(&format!("@{service}"))
    }

    fn delete(target: &str) -> Result<(), String> {
        let name = wide(target);
        // SAFETY: a NUL-ended target name.
        if unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0 {
            return Ok(());
        }
        // SAFETY: read right after the failed call.
        match unsafe { GetLastError() } {
            ERROR_NOT_FOUND => Ok(()),
            code => Err(format!("{target} could not be deleted: error {code}")),
        }
    }
}
