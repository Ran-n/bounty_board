/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.570614
+ Revised: 	2026/12/22 15:48:38.335598
*/

//! The registry, behind a trait: the per-user and machine-wide hives the app reads (start at logon, the
//! installed browsers, the installer's entry), as text values under key paths.
//!
//! A key or value that isn't there is an error of kind [`io::ErrorKind::NotFound`], every other failure keeps
//! Windows' own error, as `winreg` raised `FileNotFoundError` and `OSError`. [`WinRegistry`] is the real one;
//! [`WinRegistry::scratch`] places both hives under one per-user scratch key, so tests exercise the real calls
//! without touching the user's own entries.

#[cfg(windows)]
mod win;

#[cfg(windows)]
pub(crate) use win::wide;
#[cfg(windows)]
pub use win::{ScratchKey, WinRegistry};

use std::io;

/// Which tree a key is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hive {
    /// `HKEY_CURRENT_USER`.
    CurrentUser,
    /// `HKEY_LOCAL_MACHINE`.
    LocalMachine,
}

impl Hive {
    /// Its short name, as the log names it.
    pub fn label(self) -> &'static str {
        match self {
            Self::CurrentUser => "HKCU",
            Self::LocalMachine => "HKLM",
        }
    }
}

/// A key: its hive and its path in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RegKey<'a> {
    pub hive: Hive,
    pub path: &'a str,
}

impl<'a> RegKey<'a> {
    /// The per-user key `path`.
    pub fn user(path: &'a str) -> Self {
        Self {
            hive: Hive::CurrentUser,
            path,
        }
    }

    pub fn new(hive: Hive, path: &'a str) -> Self {
        Self { hive, path }
    }
}

/// The registry's text values.
pub trait Registry: Send + Sync {
    /// The text value `name` (`""` is the key's default value) of `key`.
    fn read(&self, key: RegKey<'_>, name: &str) -> io::Result<String>;

    /// Writes the text value `name` of `key`, which must exist.
    fn write(&self, key: RegKey<'_>, name: &str, value: &str) -> io::Result<()>;

    /// Writes the number value (`REG_DWORD`) `name` of `key`, which must exist. A registry that keeps text only
    /// refuses it.
    fn write_number(&self, key: RegKey<'_>, name: &str, value: u32) -> io::Result<()> {
        let _ = (key, name, value);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this registry keeps text values only",
        ))
    }

    /// Deletes the value `name` of `key`.
    fn delete(&self, key: RegKey<'_>, name: &str) -> io::Result<()>;

    /// The names of the keys right under `key`.
    fn subkeys(&self, key: RegKey<'_>) -> io::Result<Vec<String>>;
}

/// `error` is Windows saying the key or value isn't there.
pub fn is_missing(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
}

/// The error a missing key or value is reported as by the fakes (Windows' own `ERROR_FILE_NOT_FOUND`).
pub fn missing() -> io::Error {
    io::Error::from(io::ErrorKind::NotFound)
}
