/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.770051
+ Revised: 	2026/12/15 13:30:40.420562
*/

//! A disk that is busy, locked or watched as a test asks, on top of the real one (what the Python tests did by
//! patching `Path.read_text` and `Path.replace`).

use crate::disk::{Disk, StdDisk};
use crate::json_file::JsonSettingsRepository;
use crate::settings_file::SettingsFile;
use std::{
    io,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::Duration,
};

/// Calls it may refuse with a sharing violation, and what it did.
#[derive(Default)]
pub struct ScriptedDisk {
    /// Reads still to refuse as busy.
    pub busy_reads: Mutex<u32>,
    /// Replaces still to refuse as locked.
    pub locked_replaces: Mutex<u32>,
    /// Every replace fails, and not because the file is busy.
    pub broken: std::sync::atomic::AtomicBool,
    pub reads: Mutex<u32>,
    pub replaces: Mutex<Vec<String>>,
    /// The thread each write happened on.
    pub write_threads: Mutex<Vec<String>>,
}

fn take_one(count: &Mutex<u32>) -> bool {
    let mut count = count.lock().unwrap_or_else(PoisonError::into_inner);
    let refuse = *count > 0;
    *count = count.saturating_sub(1);
    refuse
}

fn busy(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, what)
}

impl ScriptedDisk {
    pub fn busy_for(reads: u32) -> Arc<Self> {
        let disk = Self::default();
        *disk
            .busy_reads
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = reads;
        Arc::new(disk)
    }

    pub fn locked_for(replaces: u32) -> Arc<Self> {
        let disk = Self::default();
        *disk
            .locked_replaces
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = replaces;
        Arc::new(disk)
    }

    pub fn count<T>(field: &Mutex<Vec<T>>) -> usize {
        field.lock().unwrap_or_else(PoisonError::into_inner).len()
    }
}

impl Disk for ScriptedDisk {
    fn exists(&self, path: &Path) -> bool {
        StdDisk::REAL.exists(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        StdDisk::REAL.is_dir(path)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        *self.reads.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        if take_one(&self.busy_reads) {
            return Err(busy("sharing violation"));
        }
        StdDisk::REAL.read(path)
    }

    fn write_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let name = thread::current().name().unwrap_or_default().to_owned();
        self.write_threads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(name);
        StdDisk::REAL.write_synced(path, bytes)
    }

    fn replace(&self, from: &Path, to: &Path) -> io::Result<()> {
        let name = to
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.replaces
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(name);
        if take_one(&self.locked_replaces) {
            return Err(busy("Access is denied"));
        }
        if self.broken.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(io::Error::other("the disk is gone"));
        }
        StdDisk::REAL.replace(from, to)
    }
}

/// A repository of the file at `path` on `disk`, trying again at once.
pub fn open_on(path: &Path, disk: Arc<ScriptedDisk>) -> JsonSettingsRepository {
    JsonSettingsRepository::open_on(SettingsFile {
        path: path.to_owned(),
        disk,
        pause: Duration::ZERO,
        newline: crate::format::NEWLINE,
    })
}
