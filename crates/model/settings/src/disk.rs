/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.463932
+ Revised: 	2026/12/15 13:30:40.071881
*/

//! The few file operations the settings file needs, behind a seam so the tests can make the file busy, locked or
//! slow the way Windows does (an antivirus scan, the search indexer, an editor holding it open).

use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// What the settings repository does to files.
pub(crate) trait Disk: Send + Sync {
    fn exists(&self, path: &Path) -> bool;

    fn is_dir(&self, path: &Path) -> bool;

    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// Writes `bytes` to `path` and waits until they are on the disk: a power cut after the swap that follows
    /// must not leave an empty settings file.
    fn write_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;

    /// Moves `from` to `to`, replacing what is there.
    fn replace(&self, from: &Path, to: &Path) -> io::Result<()>;
}

/// Puts a written file's bytes on the disk (`File::sync_all`); a seam, so a test can prove it happens before the
/// swap.
pub(crate) type SyncFile = fn(&fs::File, &Path) -> io::Result<()>;

fn sync_all(file: &fs::File, _path: &Path) -> io::Result<()> {
    file.sync_all()
}

/// The real file system.
pub(crate) struct StdDisk {
    sync: SyncFile,
}

impl StdDisk {
    pub(crate) const REAL: Self = Self { sync: sync_all };

    /// The real file system, with its files put on the disk by `sync` (a test watching the sync).
    #[cfg(test)]
    pub(crate) const fn synced_by(sync: SyncFile) -> Self {
        Self { sync }
    }
}

impl Disk for StdDisk {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn write_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut file = fs::File::create(path)?;
        file.write_all(bytes)?;
        file.flush()?;
        (self.sync)(&file, path)
    }

    fn replace(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }
}
