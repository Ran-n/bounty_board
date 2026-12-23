/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:58:45.122314
+ Revised: 	2026/12/22 18:28:16.191732
*/

//! The copy of the Python app's database the hand-over leaves beside it (`<file>.0x-backup`).
//!
//! A copy has that name only once it is whole: it is written as `<file>.0x-backup.part`, checked, flushed to the
//! disk and then renamed, so a start that is killed or loses power half-way leaves nothing to mistake for a backup.

use super::{Start, TARGET, start};
use crate::errors::OpenError;
use rusqlite::{Connection, OpenFlags};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Copies the Python app's database at `path`, at Alembic revision `revision`, beside it, before anything changes.
/// An earlier copy is kept when it is whole and at the same revision, and replaced when it isn't: the database is
/// still as the Python app left it.
pub(super) fn back_up(
    connection: &Connection,
    path: &Path,
    revision: &str,
) -> Result<(), OpenError> {
    let backup = beside(path, ".0x-backup");
    if backup.try_exists()? {
        match check(&backup, revision) {
            Ok(()) => {
                tracing::info!(target: TARGET, "kept the earlier copy of the Python app's database: {}", backup.display());
                return Ok(());
            }
            Err(error) => {
                tracing::warn!(target: TARGET, "the earlier copy {} is replaced: {error}", backup.display());
            }
        }
    }
    let part = beside(&backup, ".part");
    if let Err(error) = write(connection, &part).and_then(|()| keep(&part, &backup, revision)) {
        if let Err(left) = discard(&part) {
            tracing::warn!(target: TARGET, "the unfinished copy {} could not be deleted: {left}", part.display());
        }
        return Err(error);
    }
    tracing::info!(target: TARGET, "copied the Python app's database to {}", backup.display());
    Ok(())
}

/// Writes the copy to `part`, over whatever a killed start left there.
fn write(connection: &Connection, part: &Path) -> Result<(), OpenError> {
    discard(part)?;
    connection.execute("VACUUM INTO ?1", [part.to_string_lossy()])?;
    Ok(())
}

/// Makes the finished copy `part` the backup once it is known to be whole, at `revision` and on the disk.
pub(crate) fn keep(part: &Path, backup: &Path, revision: &str) -> Result<(), OpenError> {
    check(part, revision)?;
    OpenOptions::new().write(true).open(part)?.sync_all()?;
    discard(backup)?;
    Ok(fs::rename(part, backup)?)
}

/// Whether the copy at `path` is whole and the Python app's at Alembic revision `revision`. It is only read.
fn check(path: &Path, revision: &str) -> Result<(), OpenError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let copy = Connection::open_with_flags(path, flags)?;
    let found: String = copy.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
    if found != "ok" {
        return Err(OpenError::UnusableBackup { reason: found });
    }
    let state = start(&copy)?;
    if state != Start::Alembic(BTreeSet::from([revision.to_owned()])) {
        let reason = format!("it is not at Alembic revision {revision} but {state:?}");
        return Err(OpenError::UnusableBackup { reason });
    }
    Ok(())
}

/// Deletes a copy with what SQLite leaves beside one (the rollback journal of a killed start, the write-ahead log):
/// it would apply either to the next file of the same name.
fn discard(copy: &Path) -> io::Result<()> {
    for ending in ["", "-journal", "-wal", "-shm"] {
        match fs::remove_file(beside(copy, ending)) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// `path` with `ending` after its file name.
fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(ending);
    path.with_file_name(name)
}
