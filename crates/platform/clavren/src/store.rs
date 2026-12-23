/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.536594
+ Revised: 	2026/12/15 15:55:33.365661
*/

//! The licence kept on this computer: `licence.dat` in the data folder, protected with Windows DPAPI for the
//! current user ([`DpapiProtector`]).
//!
//! Every write goes to a temporary file of its own, is put on the disk, and replaces the old one whole, so a crash
//! or a power cut never leaves half a file. One copy of the app runs at a time, so there is no other writer.

use crate::TARGET;
use crate::crypto::{OS_RANDOM, RandomSource, random};
use crate::dpapi::DpapiProtector;
use bounty_board_licence::{LicenceStore, LicenceStoreError};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

/// Protects or unprotects the saved bytes.
pub type Transform = Box<dyn Fn(&[u8]) -> io::Result<Vec<u8>> + Send + Sync>;

/// The licence store needs DPAPI, which only Windows has.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the licence store needs Windows (DPAPI)")]
pub struct NeedsWindows;

/// The two steps of a save that must happen in order: the bytes on the disk, then the swap, and the random
/// source naming the temporary file (a seam, so the tests can watch the order and make each fail).
pub(crate) struct Disk {
    pub(crate) sync: fn(&fs::File) -> io::Result<()>,
    pub(crate) replace: fn(&Path, &Path) -> io::Result<()>,
    pub(crate) random: RandomSource,
}

impl Disk {
    pub(crate) const REAL: Self = Self {
        sync: fs::File::sync_all,
        replace: |from, to| fs::rename(from, to),
        random: OS_RANDOM,
    };
}

/// The licence in one file, through a protection.
pub struct FileLicenceStore {
    path: PathBuf,
    protect: Transform,
    unprotect: Transform,
    disk: Disk,
}

impl FileLicenceStore {
    pub fn new(path: PathBuf, protect: Transform, unprotect: Transform) -> Self {
        Self {
            path,
            protect,
            unprotect,
            disk: Disk::REAL,
        }
    }

    /// The store at `path`, protected with DPAPI for `product`.
    pub fn for_windows(path: PathBuf, product: &str) -> Result<Self, NeedsWindows> {
        Self::for_os(std::env::consts::OS, path, product)
    }

    pub(crate) fn for_os(os: &str, path: PathBuf, product: &str) -> Result<Self, NeedsWindows> {
        if os != "windows" {
            return Err(NeedsWindows);
        }
        let (protector, unprotector) = (DpapiProtector::new(product), DpapiProtector::new(product));
        Ok(Self::new(
            path,
            Box::new(move |plain| protector.protect(plain)),
            Box::new(move |protected| unprotector.unprotect(protected)),
        ))
    }

    #[cfg(test)]
    pub(crate) fn with_disk(mut self, disk: Disk) -> Self {
        self.disk = disk;
        self
    }

    /// A name no other write uses, beside the licence file; an error when there are no random bytes to make one.
    fn temporary(&self) -> io::Result<PathBuf> {
        let salt: [u8; 6] = random(self.disk.random).map_err(io::Error::other)?;
        let hex: String = salt.iter().map(|byte| format!("{byte:02x}")).collect();
        let name = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        Ok(self.path.with_file_name(format!("{name}.{hex}.tmp")))
    }

    fn write(&self, temporary: &Path, data: &[u8]) -> io::Result<()> {
        let protected = (self.protect)(data)?;
        fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))?;
        let mut file = fs::File::create(temporary)?;
        file.write_all(&protected)?;
        file.flush()?;
        // on disk before the swap: a power cut must not leave an empty licence file
        (self.disk.sync)(&file)?;
        drop(file);
        (self.disk.replace)(temporary, &self.path)
    }
}

impl LicenceStore for FileLicenceStore {
    fn load(&self) -> Result<Option<Vec<u8>>, LicenceStoreError> {
        let path = self.path.display();
        let protected = match fs::read(&self.path) {
            Ok(protected) => protected,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(LicenceStoreError::Unreadable(format!("{path}: {error}"))),
        };
        // damaged, or another account's or computer's
        (self.unprotect)(&protected).map(Some).map_err(|error| {
            LicenceStoreError::Failed(format!("{path} can't be unprotected: {error}"))
        })
    }

    fn save(&self, data: &[u8]) -> Result<(), LicenceStoreError> {
        let temporary = self.temporary().map_err(|error| {
            LicenceStoreError::Failed(format!("{} can't be saved: {error}", self.path.display()))
        })?;
        self.write(&temporary, data).map_err(|error| {
            match fs::remove_file(&temporary) {
                Err(left) if left.kind() != io::ErrorKind::NotFound => {
                    tracing::warn!(target: TARGET, "couldn't remove {}: {left}", temporary.display());
                }
                _ => {}
            }
            LicenceStoreError::Failed(format!("{} can't be saved: {error}", self.path.display()))
        })
    }
}
