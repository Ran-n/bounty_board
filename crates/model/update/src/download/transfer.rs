/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:47.847240
+ Revised: 	2026/12/16 00:08:21.892340
*/

//! Streaming a build into a temporary file beside where it is kept, hashing it as it goes, ending the transfer
//! early when the app quits, the file grows past the limit or it takes too long; and keeping it once proven.

use super::{Body, CHUNK, LOG, PREFIX, ReleaseFiles, proof::is_program};
use crate::{
    ports::{UpdateError, UpdateProblem, Watch},
    signature::hashes::{FileHasher, Hashes},
};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::TempPath;

/// One build's transfer: where from, under which name, and its limits.
pub(super) struct Transfer<'a> {
    pub(super) files: &'a dyn ReleaseFiles,
    pub(super) name: &'a str,
    pub(super) limit: u64,
    pub(super) time_limit: Duration,
}

fn error(problem: UpdateProblem, detail: String) -> UpdateError {
    UpdateError::new(problem, detail)
}

/// A download being saved, in its temporary file: deleted when dropped unless kept, and a delete that fails is
/// logged then (the next try deletes it again).
pub(super) struct Partial {
    file: File,
    /// Always there until the file is kept or dropped.
    path: Option<TempPath>,
    /// The bytes saved.
    size: u64,
}

impl Partial {
    fn path(&self) -> &Path {
        self.path.as_deref().unwrap_or(Path::new(""))
    }

    /// Moves the file to `to`, which it replaces.
    fn persist(mut self, to: &Path) -> std::io::Result<()> {
        self.path.take().map_or(Ok(()), |path| {
            path.persist(to).map_err(|failure| failure.error)
        })
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        let Some(path) = self.path.take() else {
            return;
        };
        let shown = path.display().to_string();
        if let Err(failure) = path.close() {
            tracing::warn!(target: LOG, "could not delete {shown}: {failure}");
        }
    }
}

impl Transfer<'_> {
    /// The build at `url`, saved in a new temporary file in `folder` and hashed; the file is deleted whenever
    /// this fails.
    pub(super) fn save(
        &self,
        url: &str,
        folder: &Path,
        mut watch: Watch<'_>,
    ) -> Result<(Partial, Hashes), UpdateError> {
        let disk = |error: std::io::Error| error_disk(folder, &error);
        std::fs::create_dir_all(folder).map_err(|error| {
            self::error(
                UpdateProblem::Disk,
                format!("creating {}: {error}", folder.display()),
            )
        })?;
        clear_earlier_tries(folder);
        let (file, path) = tempfile::Builder::new()
            .prefix(PREFIX)
            .tempfile_in(folder)
            .map_err(disk)?
            .into_parts();
        let mut partial = Partial {
            file,
            path: Some(path),
            size: 0,
        };
        let mut body = self
            .files
            .open(url)
            .map_err(|failure| error(UpdateProblem::Unreachable, failure.0))?;
        if body.length.is_some_and(|length| length > self.limit) {
            return Err(self.too_large());
        }
        (watch.progress)(0, body.length);
        let (done, hashes) = self.copy(&mut body, &mut partial, &mut watch)?;
        if let Some(total) = body.length
            && done != total
        {
            let detail = format!("{}: cut short at {done} of {total} bytes", self.name);
            return Err(error(UpdateProblem::Unreachable, detail));
        }
        partial.file.sync_all().map_err(disk)?;
        partial.size = done;
        Ok((partial, hashes))
    }

    /// Writes `body` to `file` chunk by chunk while hashing it; `progress` gets the bytes so far.
    fn copy(
        &self,
        body: &mut Body,
        partial: &mut Partial,
        watch: &mut Watch<'_>,
    ) -> Result<(u64, Hashes), UpdateError> {
        let started = Instant::now();
        let mut hasher = FileHasher::default();
        let mut buffer = vec![0_u8; CHUNK];
        let mut done = 0_u64;
        loop {
            let count = body.reader.read(&mut buffer).map_err(|failure| {
                error(
                    UpdateProblem::Unreachable,
                    format!("{}: {failure}", self.name),
                )
            })?;
            if count == 0 {
                return Ok((done, hasher.finish()));
            }
            self.go_on(done, started, watch.stop)?;
            done += count as u64;
            if done > self.limit {
                return Err(self.too_large());
            }
            partial
                .file
                .write_all(&buffer[..count])
                .map_err(|failure| error_disk(partial.path(), &failure))?;
            hasher.update(&buffer[..count]);
            (watch.progress)(done, body.length);
        }
    }

    /// Whether the transfer may go on: the app isn't quitting and it hasn't taken too long.
    fn go_on(
        &self,
        done: u64,
        started: Instant,
        stop: &bounty_board_core::StopSignal,
    ) -> Result<(), UpdateError> {
        if stop.is_set() {
            let detail = format!("{}: stopped at {done} bytes", self.name);
            return Err(error(UpdateProblem::Cancelled, detail));
        }
        if started.elapsed() > self.time_limit {
            let minutes = self.time_limit.as_secs() / 60;
            tracing::warn!(target: LOG, "the download of {} took longer than {minutes} minutes", self.name);
            let detail = format!("{}: took longer than {minutes} minutes", self.name);
            return Err(error(UpdateProblem::Unreachable, detail));
        }
        Ok(())
    }

    fn too_large(&self) -> UpdateError {
        error(
            UpdateProblem::Damaged,
            format!("{}: over {} bytes", self.name, self.limit),
        )
    }
}

/// Deletes the partial downloads an earlier try left in `folder` (a killed run's `bounty-board-update-*`): a
/// build is always downloaded whole again, never resumed. One that won't go is logged and left for the next try.
fn clear_earlier_tries(folder: &Path) {
    // An entry that can't be read ends the listing, as it would in Python: nothing is deleted half-listed.
    let listed = std::fs::read_dir(folder).and_then(Iterator::collect::<std::io::Result<Vec<_>>>);
    let entries = match listed {
        Ok(entries) => entries,
        Err(failure) => {
            tracing::warn!(target: LOG, "could not look for earlier tries in {}: {failure}", folder.display());
            return;
        }
    };
    let earlier = entries
        .into_iter()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(PREFIX));
    for entry in earlier {
        let path = entry.path();
        match std::fs::remove_file(&path) {
            Ok(()) => {
                tracing::info!(target: LOG, "deleted {}, left by an earlier try", path.display())
            }
            Err(failure) => {
                tracing::warn!(target: LOG, "could not delete {}: {failure}", path.display());
            }
        }
    }
}

fn error_disk(path: &Path, failure: &std::io::Error) -> UpdateError {
    error(
        UpdateProblem::Disk,
        format!("writing {}: {failure}", path.display()),
    )
}

/// The proven download, kept as `program` (replacing one an earlier try left) once it is seen to be a program.
pub(super) fn keep(file: Partial, program: &Path, name: &str) -> Result<PathBuf, UpdateError> {
    let mut head = [0_u8; 2];
    let read = File::open(file.path())
        .and_then(|mut opened| opened.read(&mut head))
        .map_err(|failure| error_disk(file.path(), &failure))?;
    if !is_program(&head[..read]) {
        return Err(error(
            UpdateProblem::Damaged,
            format!("{name} is not a Windows program"),
        ));
    }
    let size = file.size;
    file.persist(program)
        .map_err(|failure| error_disk(program, &failure))?;
    tracing::info!(target: LOG, "{name} downloaded and checked ({size} bytes)");
    Ok(program.to_path_buf())
}
