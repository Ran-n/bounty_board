/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:39:36.195882
+ Revised: 	2026/12/22 15:39:36.195882
*/

//! Keeping the tile cache in bounds: every tile the Map tab ever fetched would otherwise stay for good.
//!
//! [`tidy`] walks the cache folder and deletes, in this order:
//!
//! 1. a `.part` file older than [`PART_GRACE`]: a write a killed or crashed run never finished (one being
//!    written now is younger);
//! 2. a `.tile` older than [`KEEP_FOR`]: a kept tile is written again whenever it is shown past its age limit, so
//!    one this old hasn't been shown for months and is only fetched again if it ever is;
//! 3. then, while the tiles left take more than the size limit ([`CACHE_LIMIT`] by default), the oldest first.
//!
//! Anything else in the folder is left alone. A file that can't be read or deleted is logged and left for the
//! next tidy.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::TARGET;

/// The most the kept tiles may take on disk.
pub const CACHE_LIMIT: u64 = 200 * 1024 * 1024;
/// How long a kept tile may go unwritten before it is deleted: three times [`MAX_AGE`](crate::MAX_AGE).
pub const KEEP_FOR: Duration = Duration::from_secs(90 * 24 * 60 * 60);
/// How old a `.part` file must be before it counts as left by an earlier run.
pub const PART_GRACE: Duration = Duration::from_secs(10 * 60);
/// The cache is tidied at the first tile kept in a run and then every this many tiles kept.
pub const TIDY_EVERY: u64 = 2000;

/// The bounds a tidy holds the cache to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bounds {
    pub(crate) limit: u64,
    pub(crate) keep_for: Duration,
    pub(crate) part_grace: Duration,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            limit: CACHE_LIMIT,
            keep_for: KEEP_FOR,
            part_grace: PART_GRACE,
        }
    }
}

/// What a tidy did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tidied {
    pub(crate) removed: usize,
    pub(crate) failed: usize,
    /// The bytes the tiles left take.
    pub(crate) kept: u64,
}

/// A kept tile: where, when it was written, and its size.
struct KeptFile {
    path: PathBuf,
    written: SystemTime,
    size: u64,
}

/// Holds the cache in `dir` to `bounds` at `now`.
pub(crate) fn tidy(dir: &Path, bounds: &Bounds, now: SystemTime) -> Tidied {
    let mut done = Tidied::default();
    let mut tiles = Vec::new();
    for (path, written, size) in files_in(dir, &mut done) {
        let age = now.duration_since(written).unwrap_or_default();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with(".part") {
            if age > bounds.part_grace {
                delete(&path, &mut done);
            }
        } else if name.ends_with(".tile") {
            if age > bounds.keep_for {
                delete(&path, &mut done);
            } else {
                tiles.push(KeptFile {
                    path,
                    written,
                    size,
                });
            }
        }
    }
    tiles.sort_by_key(|tile| tile.written);
    let mut kept: u64 = tiles.iter().map(|tile| tile.size).sum();
    for tile in &tiles {
        if kept <= bounds.limit {
            break;
        }
        if delete(&tile.path, &mut done) {
            kept -= tile.size;
        }
    }
    done.kept = kept;
    if done.removed > 0 || done.failed > 0 {
        tracing::info!(target: TARGET, "tile cache tidied: {} files deleted, {} couldn't be, {} bytes kept", done.removed, done.failed, kept);
    }
    done
}

/// Every file under `dir` with when it was written and its size; a folder or file that can't be read is logged
/// and counted as failed. No folder at all is an empty cache.
fn files_in(dir: &Path, done: &mut Tidied) -> Vec<(PathBuf, SystemTime, u64)> {
    let mut files = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                tracing::warn!(target: TARGET, "the tile cache folder {} can't be listed: {error}", folder.display());
                done.failed += 1;
                continue;
            }
        };
        for entry in entries {
            let read = entry.and_then(|entry| {
                let meta = entry.metadata()?;
                Ok((entry.path(), meta.is_dir(), meta.modified()?, meta.len()))
            });
            match read {
                Ok((path, true, ..)) => folders.push(path),
                Ok((path, false, written, size)) => files.push((path, written, size)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    tracing::warn!(target: TARGET, "a file in the tile cache {} can't be read: {error}", folder.display());
                    done.failed += 1;
                }
            }
        }
    }
    files
}

/// Deletes `path`; whether it is gone.
fn delete(path: &Path, done: &mut Tidied) -> bool {
    match std::fs::remove_file(path) {
        Ok(()) => {
            done.removed += 1;
            true
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => {
            tracing::warn!(target: TARGET, "kept tile {} can't be deleted: {error}", path.display());
            done.failed += 1;
            false
        }
    }
}
