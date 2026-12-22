/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.503046
+ Revised: 	2026/12/22 15:48:38.383911
*/

//! The real registry, through `advapi32`.

use super::{Hive, RegKey, Registry};
use std::{io, ptr};
use windows_sys::Win32::{
    Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_KEY_DELETED, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, WIN32_ERROR,
    },
    System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ENUMERATE_SUB_KEYS, KEY_READ,
        KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_EXPAND_SZ,
        RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteKeyW,
        RegDeleteTreeW, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
    },
};

/// `text` as a NUL-ended UTF-16 string.
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn checked(status: WIN32_ERROR) -> io::Result<()> {
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

/// An open key, closed when dropped.
struct Open(HKEY);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: the handle came from RegOpenKeyExW or RegCreateKeyExW and is closed once, here.
        unsafe { RegCloseKey(self.0) };
    }
}

/// The real registry. Paths are taken under each hive as given, or, for a scratch registry, under one per-user
/// key that stands in for both hives.
#[derive(Debug, Clone, Default)]
pub struct WinRegistry {
    scratch: Option<String>,
}

impl WinRegistry {
    /// The registry itself.
    pub fn new() -> Self {
        Self::default()
    }

    /// Both hives placed under `HKCU\<base>\HKCU` and `HKCU\<base>\HKLM` (tests).
    pub fn scratch(base: &str) -> Self {
        Self {
            scratch: Some(base.to_owned()),
        }
    }

    fn place(&self, key: RegKey<'_>) -> (HKEY, String) {
        let (hive, path) = (key.hive, key.path);
        match (&self.scratch, hive) {
            (Some(base), _) => (
                HKEY_CURRENT_USER,
                format!("{base}\\{}\\{path}", hive.label()),
            ),
            (None, Hive::CurrentUser) => (HKEY_CURRENT_USER, path.to_owned()),
            (None, Hive::LocalMachine) => (HKEY_LOCAL_MACHINE, path.to_owned()),
        }
    }

    fn open(&self, key: RegKey<'_>, access: u32) -> io::Result<Open> {
        let (root, path) = self.place(key);
        let mut handle: HKEY = ptr::null_mut();
        // SAFETY: the path is NUL-ended and `handle` is a valid place for the handle.
        checked(unsafe { RegOpenKeyExW(root, wide(&path).as_ptr(), 0, access, &mut handle) })?;
        Ok(Open(handle))
    }
}

impl Registry for WinRegistry {
    fn read(&self, key: RegKey<'_>, name: &str) -> io::Result<String> {
        let (root, path) = self.place(key);
        let (path, name) = (wide(&path), wide(name));
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
        let mut size = 0_u32;
        // SAFETY: both strings are NUL-ended; a null buffer asks for the size only.
        let call = |data: *mut u16, size: &mut u32| unsafe {
            RegGetValueW(
                root,
                path.as_ptr(),
                name.as_ptr(),
                flags,
                ptr::null_mut(),
                data.cast(),
                size,
            )
        };
        checked(call(ptr::null_mut(), &mut size))?;
        let mut buffer = vec![0_u16; (size as usize).div_ceil(2)];
        checked(call(buffer.as_mut_ptr(), &mut size))?;
        let length = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        Ok(String::from_utf16_lossy(&buffer[..length]))
    }

    fn write(&self, key: RegKey<'_>, name: &str, value: &str) -> io::Result<()> {
        let key = self.open(key, KEY_SET_VALUE)?;
        let data = wide(value);
        let bytes = u32::try_from(data.len() * 2).map_err(io::Error::other)?;
        // SAFETY: the key is open for writing, the name and data are NUL-ended and `bytes` is the data's size.
        checked(unsafe {
            RegSetKeyValueW(
                key.0,
                ptr::null(),
                wide(name).as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                bytes,
            )
        })
    }

    fn write_number(&self, key: RegKey<'_>, name: &str, value: u32) -> io::Result<()> {
        let key = self.open(key, KEY_SET_VALUE)?;
        let data = value.to_le_bytes();
        // SAFETY: the key is open for writing, the name is NUL-ended and the data is the 4 bytes of a DWORD.
        checked(unsafe {
            RegSetKeyValueW(
                key.0,
                ptr::null(),
                wide(name).as_ptr(),
                REG_DWORD,
                data.as_ptr().cast(),
                4,
            )
        })
    }

    fn delete(&self, key: RegKey<'_>, name: &str) -> io::Result<()> {
        let key = self.open(key, KEY_SET_VALUE)?;
        // SAFETY: the key is open for writing and the name is NUL-ended.
        checked(unsafe { RegDeleteKeyValueW(key.0, ptr::null(), wide(name).as_ptr()) })
    }

    fn subkeys(&self, key: RegKey<'_>) -> io::Result<Vec<String>> {
        let key = self.open(key, KEY_READ | KEY_ENUMERATE_SUB_KEYS)?;
        let mut names = Vec::new();
        loop {
            let mut buffer = [0_u16; 256];
            let mut length = buffer.len() as u32;
            let index = u32::try_from(names.len()).map_err(io::Error::other)?;
            // SAFETY: the key is open for enumeration and `length` is the buffer's size in characters.
            let status = unsafe {
                RegEnumKeyExW(
                    key.0,
                    index,
                    buffer.as_mut_ptr(),
                    &mut length,
                    ptr::null(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                return Ok(names);
            }
            checked(status)?;
            names.push(String::from_utf16_lossy(&buffer[..length as usize]));
        }
    }
}

/// Where the scratch keys are made.
const SCRATCH_ROOT: &str = "Software\\BountyBoardTests";

/// A per-user scratch key for the tests of the real registry, deleted with everything under it when dropped.
pub struct ScratchKey {
    pub base: String,
}

impl ScratchKey {
    /// A new, empty `HKCU\Software\BountyBoardTests\<name>-<process>-<nanos>`.
    pub fn new(name: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos());
        let base = format!("{SCRATCH_ROOT}\\{name}-{}-{nanos}", std::process::id());
        Self { base }
    }

    /// The registry with both hives under this key.
    pub fn registry(&self) -> WinRegistry {
        WinRegistry::scratch(&self.base)
    }

    /// Creates the key `path` of `hive` under the scratch key.
    ///
    /// Another test's drop may delete the shared root between its creation and its child's, which Windows answers
    /// with `ERROR_KEY_DELETED` or `ERROR_FILE_NOT_FOUND`: the creation is then simply made again, a few times at most.
    pub fn create(&self, hive: Hive, path: &str) -> io::Result<()> {
        let full = wide(&format!("{}\\{}\\{path}", self.base, hive.label()));
        let mut status = ERROR_KEY_DELETED;
        for _ in 0..SCRATCH_TRIES {
            status = create_key(&full);
            if status != ERROR_KEY_DELETED && status != ERROR_FILE_NOT_FOUND {
                break;
            }
        }
        checked(status)
    }
}

/// How many times a scratch key is created again when a racing drop deleted its root.
const SCRATCH_TRIES: usize = 20;

/// Creates the per-user key at the NUL-ended `path` and closes it.
fn create_key(path: &[u16]) -> WIN32_ERROR {
    let mut key: HKEY = ptr::null_mut();
    // SAFETY: the path is NUL-ended and `key` is a valid place for the handle.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            ptr::null(),
            &mut key,
            ptr::null_mut(),
        )
    };
    if status == ERROR_SUCCESS {
        drop(Open(key));
    }
    status
}

impl Drop for ScratchKey {
    fn drop(&mut self) {
        // SAFETY: the path is NUL-ended; only the scratch key's own tree is deleted.
        let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.base).as_ptr()) };
        // SAFETY: as above: the now empty key itself, then its parent when no other test's key is left in it.
        let removed = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(&self.base).as_ptr()) };
        if status != ERROR_SUCCESS || removed != ERROR_SUCCESS {
            tracing::warn!(target: "bounty_board::registry", "could not delete the scratch key {}: error {status}, {removed}", self.base);
        }
        // SAFETY: as above; this fails (and is meant to) while another test's key is still in it.
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(SCRATCH_ROOT).as_ptr()) };
    }
}
