/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.328337
+ Revised: 	2026/12/15 16:30:04.356172
*/

//! Windows DPAPI for the current user, with the product code as entropy (`clavren:<product>`, as the Rust
//! `clavren-client` crate does), so a copied licence file is useless on another computer or account, and one
//! product's file can't stand in for another's.

use std::io;

/// DPAPI in CurrentUser scope for one product.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpapiProtector {
    entropy: Vec<u8>,
}

/// Which way DPAPI goes.
#[derive(Clone, Copy)]
enum Direction {
    Protect,
    Unprotect,
}

impl DpapiProtector {
    pub fn new(product: &str) -> Self {
        Self {
            entropy: format!("clavren:{product}").into_bytes(),
        }
    }

    pub fn protect(&self, plain: &[u8]) -> io::Result<Vec<u8>> {
        call(Direction::Protect, plain, &self.entropy)
    }

    /// The plain bytes; an error when `protected` is damaged, or another account's, computer's or product's.
    pub fn unprotect(&self, protected: &[u8]) -> io::Result<Vec<u8>> {
        call(Direction::Unprotect, protected, &self.entropy)
    }
}

/// DPAPI's refusal (`GetLastError`'s code, signed as Python's `ctypes` gives it), worded as the Python app's `OSError(GetLastError(), "DPAPI refused the licence data")` reads.
#[cfg(any(windows, test))]
pub(crate) fn refused(code: Option<i32>) -> io::Error {
    let code = code.unwrap_or_default();
    let kind = io::Error::from_raw_os_error(code).kind();
    io::Error::new(
        kind,
        format!("[Errno {code}] DPAPI refused the licence data"),
    )
}

#[cfg(not(windows))]
fn call(_: Direction, _: &[u8], _: &[u8]) -> io::Result<Vec<u8>> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "DPAPI is Windows only",
    ))
}

#[cfg(windows)]
use windows_sys::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB;

/// `bytes` as DPAPI takes them (it only reads them).
#[cfg(windows)]
fn blob(bytes: &[u8]) -> io::Result<CRYPT_INTEGER_BLOB> {
    let size = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    Ok(CRYPT_INTEGER_BLOB {
        cbData: size,
        pbData: bytes.as_ptr().cast_mut(),
    })
}

#[cfg(windows)]
fn call(direction: Direction, data: &[u8], entropy: &[u8]) -> io::Result<Vec<u8>> {
    use std::ptr;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    let (source, salt) = (blob(data)?, blob(entropy)?);
    let mut output = CRYPT_INTEGER_BLOB::default();
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: the blobs point at buffers alive for the call; Windows allocates `output`.
    let ok = unsafe {
        match direction {
            Direction::Protect => CryptProtectData(
                &raw const source,
                ptr::null(),
                &raw const salt,
                ptr::null(),
                ptr::null(),
                flags,
                &raw mut output,
            ),
            Direction::Unprotect => CryptUnprotectData(
                &raw const source,
                ptr::null_mut(),
                &raw const salt,
                ptr::null(),
                ptr::null(),
                flags,
                &raw mut output,
            ),
        }
    };
    if ok == 0 {
        return Err(refused(io::Error::last_os_error().raw_os_error()));
    }
    // SAFETY: the call succeeded, so `output` is Windows' to take.
    Ok(unsafe { take(output) })
}

/// The bytes Windows returned, wiped (they may be the plain device key) and freed.
///
/// # Safety
/// `output` holds `cbData` bytes Windows allocated with `LocalAlloc`, not yet freed.
#[cfg(windows)]
unsafe fn take(output: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    use windows_sys::Win32::Foundation::LocalFree;
    let size = usize::try_from(output.cbData).unwrap_or_default();
    // SAFETY: the caller's promise.
    unsafe {
        let bytes = std::slice::from_raw_parts(output.pbData, size).to_vec();
        std::ptr::write_bytes(output.pbData, 0, size);
        LocalFree(output.pbData.cast());
        bytes
    }
}
