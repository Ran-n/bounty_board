/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.548631
+ Revised: 	2026/12/20 01:59:01.678061
*/

//! Generic credentials by target name ([`Credentials`]), and the Windows Credential Manager's
//! ([`CredentialManager`]).

use crate::backend::BackendError;

/// A stored generic credential: its user name and its secret's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credential {
    pub user_name: String,
    pub blob: Vec<u8>,
}

/// Generic credentials by target name.
pub trait Credentials: Send + Sync {
    /// The credential at `target`, `None` when there is none.
    fn read(&self, target: &str) -> Result<Option<Credential>, BackendError>;

    /// Stores `credential` at `target`, replacing what is there.
    fn write(&self, target: &str, credential: &Credential) -> Result<(), BackendError>;

    /// Deletes the credential at `target`; none there is no error.
    fn delete(&self, target: &str) -> Result<(), BackendError>;
}

#[cfg(all(test, windows))]
pub(crate) use windows::worded;
#[cfg(windows)]
pub use windows::{COMMENT, CredentialManager, PERSIST};

#[cfg(windows)]
mod windows {
    use super::{Credential, Credentials};
    use crate::backend::BackendError;
    use bounty_board_core::python::repr::quoted;
    use std::{
        io, ptr,
        sync::{Mutex, MutexGuard, PoisonError},
    };
    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST, CRED_PERSIST_ENTERPRISE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW,
        CredFree, CredReadW, CredWriteW,
    };

    /// How long a credential lasts: the user's roaming profile, as python-keyring's default.
    pub const PERSIST: CRED_PERSIST = CRED_PERSIST_ENTERPRISE;
    /// The comment written with each credential (python-keyring writes its own; neither app reads it).
    pub const COMMENT: &str = "Stored by Bounty Board";

    /// The Windows Credential Manager of the signed-in user.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct CredentialManager;

    /// One call at a time. Called at once from several threads of one process, writes and deletes were seen
    /// lost (2026-12-15, the tests run 40 times: 4 failed and 33 credentials were left behind; one at a time,
    /// none in 30 runs). Why Windows loses them is not established.
    fn one_at_a_time() -> MutexGuard<'static, ()> {
        static CALLS: Mutex<()> = Mutex::new(());
        CALLS.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Text Windows gave as a NUL-terminated UTF-16 string ("" for none).
    ///
    /// # Safety
    /// `text` is null or points at a NUL-terminated UTF-16 string.
    unsafe fn from_wide(text: *const u16) -> String {
        if text.is_null() {
            return String::new();
        }
        // SAFETY: the caller's promise: a NUL ends it.
        let length = (0..)
            .take_while(|&at| unsafe { *text.add(at) } != 0)
            .count();
        // SAFETY: `length` units were just read.
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) })
    }

    /// The last Windows error of `function`, as pywintypes words it: `(5, 'CredRead', 'Access is denied.')`.
    fn failure(function: &str, code: u32) -> BackendError {
        let message = io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(i32::MAX));
        worded(function, code, &message.to_string())
    }

    /// [`failure`] with Windows' `message`, in the user's language, quoted as Python's `repr` quotes it.
    pub(crate) fn worded(function: &str, code: u32, message: &str) -> BackendError {
        let (function, message) = (quoted(function), quoted(message));
        BackendError::new("error", format!("({code}, {function}, {message})"))
    }

    impl Credentials for CredentialManager {
        fn read(&self, target: &str) -> Result<Option<Credential>, BackendError> {
            let target = wide(target);
            let mut found: *mut CREDENTIALW = ptr::null_mut();
            let _one = one_at_a_time();
            // SAFETY: a NUL-terminated target and a place for the answer, which Windows allocates.
            if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &raw mut found) } == 0 {
                // SAFETY: read right after the failed call.
                let code = unsafe { GetLastError() };
                return if code == ERROR_NOT_FOUND {
                    Ok(None)
                } else {
                    Err(failure("CredRead", code))
                };
            }
            // SAFETY: the call succeeded, so `found` is a credential Windows filled in, freed right after.
            let credential = unsafe {
                let found_ref = &*found;
                let blob = if found_ref.CredentialBlob.is_null() {
                    Vec::new()
                } else {
                    let size = usize::try_from(found_ref.CredentialBlobSize).unwrap_or_default();
                    std::slice::from_raw_parts(found_ref.CredentialBlob, size).to_vec()
                };
                let user_name = from_wide(found_ref.UserName);
                CredFree(found.cast());
                Credential { user_name, blob }
            };
            Ok(Some(credential))
        }

        fn write(&self, target: &str, credential: &Credential) -> Result<(), BackendError> {
            let (mut target, mut user_name, mut comment) =
                (wide(target), wide(&credential.user_name), wide(COMMENT));
            let mut blob = credential.blob.clone();
            let size = u32::try_from(blob.len())
                .map_err(|_| BackendError::new("error", "the secret is too large"))?;
            let written = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: target.as_mut_ptr(),
                Comment: comment.as_mut_ptr(),
                CredentialBlobSize: size,
                CredentialBlob: blob.as_mut_ptr(),
                Persist: PERSIST,
                UserName: user_name.as_mut_ptr(),
                ..CREDENTIALW::default()
            };
            let _one = one_at_a_time();
            // SAFETY: every pointer is to a buffer alive until the call returns.
            let ok = unsafe { CredWriteW(&raw const written, 0) } != 0;
            blob.fill(0);
            // SAFETY: read right after the call.
            if ok {
                Ok(())
            } else {
                Err(failure("CredWrite", unsafe { GetLastError() }))
            }
        }

        fn delete(&self, target: &str) -> Result<(), BackendError> {
            let target = wide(target);
            let _one = one_at_a_time();
            // SAFETY: a NUL-terminated target.
            if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0 {
                return Ok(());
            }
            // SAFETY: read right after the failed call.
            match unsafe { GetLastError() } {
                ERROR_NOT_FOUND => Ok(()),
                code => Err(failure("CredDelete", code)),
            }
        }
    }
}

/// Shared credentials are credentials (a store a test looks into while the keyring uses it).
impl<T: Credentials + ?Sized> Credentials for std::sync::Arc<T> {
    fn read(&self, target: &str) -> Result<Option<Credential>, BackendError> {
        (**self).read(target)
    }

    fn write(&self, target: &str, credential: &Credential) -> Result<(), BackendError> {
        (**self).write(target, credential)
    }

    fn delete(&self, target: &str) -> Result<(), BackendError> {
        (**self).delete(target)
    }
}
