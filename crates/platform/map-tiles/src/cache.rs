/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:33.260716
+ Revised: 	2026/12/22 15:40:15.299427
*/

//! The disk cache of tiles: the bytes the server sent, one file per tile, and how old each is.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use bounty_board_map::{Tile, TileKey};

use crate::TARGET;
use crate::esri::service;
use crate::tidy::{Bounds, TIDY_EVERY, tidy};

/// A kept tile, by how old it is.
pub(crate) enum Kept {
    /// Younger than the age limit: used without asking the server.
    Fresh(Tile),
    /// Older: fetched again, and used only while the server can't be reached.
    Stale(Tile),
    /// None kept (or none that could be read).
    Missing,
}

/// The tiles kept in one folder, held to its bounds (`tidy`); clones share the count of tiles kept.
#[derive(Clone, Debug)]
pub(crate) struct TileCache {
    pub(crate) dir: PathBuf,
    pub(crate) max_age: Duration,
    pub(crate) bounds: Bounds,
    /// Tiles kept in this run: the first and every [`TIDY_EVERY`]th tidy the folder.
    saved: Arc<AtomicU64>,
    /// Held while a tidy runs: a second one at the same time is skipped.
    tidying: Arc<Mutex<()>>,
}

impl TileCache {
    pub(crate) fn new(dir: PathBuf, max_age: Duration) -> Self {
        Self {
            dir,
            max_age,
            bounds: Bounds::default(),
            saved: Arc::default(),
            tidying: Arc::default(),
        }
    }

    /// Tidies the folder when this is the first tile kept in the run or another [`TIDY_EVERY`] were kept since,
    /// unless a tidy is running already.
    fn tidy_when_due(&self) {
        if !self
            .saved
            .fetch_add(1, Ordering::AcqRel)
            .is_multiple_of(TIDY_EVERY)
        {
            return;
        }
        if let Ok(_one) = self.tidying.try_lock() {
            tidy(&self.dir, &self.bounds, SystemTime::now());
        }
    }

    /// Where `key` is kept (whether it is there or not): `<dir>/<service>/<z>/<x>/<y>.tile`.
    pub(crate) fn path_for(&self, key: TileKey) -> PathBuf {
        self.dir
            .join(service(key.layer))
            .join(key.zoom.to_string())
            .join(key.x.to_string())
            .join(format!("{}.tile", key.y))
    }

    /// The kept copy of `key`, decoded. A copy that can't be read is logged and counts as none; one that no
    /// longer decodes is deleted too, so it is fetched again.
    pub(crate) fn read(&self, key: TileKey) -> Kept {
        let path = self.path_for(key);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Kept::Missing,
            Err(error) => {
                tracing::warn!(target: TARGET, "kept tile {} can't be read: {error}", path.display());
                return Kept::Missing;
            }
        };
        match decode(&bytes) {
            Ok(tile) if self.is_fresh(&path) => Kept::Fresh(tile),
            Ok(tile) => Kept::Stale(tile),
            Err(error) => {
                tracing::warn!(target: TARGET, "kept tile {} is unreadable, fetching it again: {error}", path.display());
                remove(&path);
                Kept::Missing
            }
        }
    }

    /// Whether the file at `path` was written less than the age limit ago.
    fn is_fresh(&self, path: &Path) -> bool {
        let written = std::fs::metadata(path).and_then(|meta| meta.modified());
        self.is_young(path, written, SystemTime::now())
    }

    /// Whether a tile `written` then is younger than the age limit at `now`. A write time that can't be read is
    /// logged and counts as old (the tile is fetched again, and kept again); one after `now` (a clock set back)
    /// is logged and counts as `now`.
    pub(crate) fn is_young(
        &self,
        path: &Path,
        written: std::io::Result<SystemTime>,
        now: SystemTime,
    ) -> bool {
        let written = match written {
            Ok(written) => written,
            Err(error) => {
                tracing::warn!(target: TARGET, "kept tile {} has no readable age, fetching it again: {error}", path.display());
                return false;
            }
        };
        let age = now.duration_since(written).unwrap_or_else(|error| {
            tracing::warn!(target: TARGET, "kept tile {} was written {:?} in the future, counting it as new", path.display(), error.duration());
            Duration::ZERO
        });
        age < self.max_age
    }

    /// Keeps `bytes` as `key`'s tile (tidying the folder first when that is due) through a temp file of its own beside it (two threads fetching one tile
    /// must not share one), renamed over the name; the temp file is gone afterwards, whatever happened.
    pub(crate) fn save(&self, key: TileKey, bytes: &[u8]) -> std::io::Result<()> {
        self.tidy_when_due();
        let path = self.path_for(key);
        let dir = path.parent().unwrap_or(&self.dir);
        std::fs::create_dir_all(dir)?;
        let mut partial = tempfile::Builder::new()
            .prefix(&format!("{}.", key.y))
            .suffix(".part")
            .tempfile_in(dir)?;
        partial.write_all(bytes)?;
        partial
            .persist(&path)
            .map(drop)
            .map_err(|error| error.error)
    }
}

/// Deletes an unreadable kept tile; a failure is logged (the next read finds it unreadable again).
fn remove(path: &Path) {
    if let Err(error) = std::fs::remove_file(path) {
        tracing::error!(target: TARGET, "unreadable kept tile {} can't be deleted: {error}", path.display());
    }
}

/// The tile in `bytes` (JPEG or PNG, told apart by their content), as RGBA pixels.
pub(crate) fn decode(bytes: &[u8]) -> Result<Tile, image::ImageError> {
    let pixels = image::load_from_memory(bytes)?.into_rgba8();
    let (width, height) = pixels.dimensions();
    Ok(Tile {
        width,
        height,
        rgba: pixels.into_raw(),
    })
}
