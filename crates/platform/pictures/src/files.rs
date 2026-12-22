/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:22.553301
+ Revised: 	2026/12/22 12:26:29.131989
*/

//! [`PictureFiles`] on disk, one folder per kind of picture: one file per picture address, named by
//! [`file_name`], written atomically (a temp file of its own, then renamed over the name).

use crate::fetch::{Limits, fetch_picture};
use crate::names::{file_name, is_file_name};
use bounty_board_core::pictures::{Clearing, PictureError, PictureFiles, Removed};
use bounty_board_http::{Client, safe_url};
use std::collections::HashSet;
use std::fs::DirEntry;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::NamedTempFile;

const TARGET: &str = "bounty_board::picture_files";

/// How a written temp file takes its picture's name (a rename over it); the tests watch or break it.
pub(crate) type Persist = Arc<dyn Fn(NamedTempFile, &Path) -> std::io::Result<()> + Send + Sync>;

/// The saved copies of one kind of picture, downloaded over HTTP.
#[derive(Clone)]
pub struct HttpPictureFiles {
    dir: PathBuf,
    client: Client,
    limits: Limits,
    kind: String,
    persist: Persist,
}

impl HttpPictureFiles {
    /// Prize pictures in `dir`, with the default [`Limits`].
    pub fn new(dir: impl Into<PathBuf>, client: Client) -> Self {
        Self {
            dir: dir.into(),
            client,
            limits: Limits::default(),
            kind: "prize picture".to_owned(),
            persist: Arc::new(persist),
        }
    }

    /// The same files, naming their pictures `kind` in the log ("prize picture", "product picture").
    pub fn with_kind(self, kind: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            ..self
        }
    }

    pub fn with_limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// The same files, renaming each written temp file onto its picture with `persist`.
    #[cfg(test)]
    pub(crate) fn with_persist(self, persist: Persist) -> Self {
        Self { persist, ..self }
    }

    /// Where the picture at `url` is kept (whether it is there or not).
    pub fn path_for(&self, url: &str) -> PathBuf {
        self.dir.join(file_name(url))
    }

    /// Writes `content` to `target` through a temp file of its own: two threads fetching the same address must
    /// not write one shared `.part`. The temp file is gone afterwards, whatever happened.
    fn save(&self, content: &[u8], target: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let mut partial = partial_file(&self.dir, target)?;
        partial.write_all(content)?;
        (self.persist)(partial, target)
    }
}

/// `partial` renamed onto `target` (replacing it); on failure the temp file is deleted.
fn persist(partial: NamedTempFile, target: &Path) -> std::io::Result<()> {
    partial
        .persist(target)
        .map(drop)
        .map_err(|error| error.error)
}

/// A new temp file beside `target`, named `<target's name>.<random>.part`.
fn partial_file(dir: &Path, target: &Path) -> std::io::Result<NamedTempFile> {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    tempfile::Builder::new()
        .prefix(&format!("{name}."))
        .suffix(".part")
        .tempfile_in(dir)
}

impl PictureFiles for HttpPictureFiles {
    fn has(&self, url: &str) -> bool {
        self.path_for(url).is_file()
    }

    fn download(&self, url: &str) -> Result<(), PictureError> {
        let shown = safe_url(url);
        let content = fetch_picture(&self.client, url, &self.limits).map_err(|error| {
            tracing::warn!(target: TARGET, "{} {shown} unavailable: {error}", self.kind);
            PictureError(format!("{shown}: {error}"))
        })?;
        let target = self.path_for(url);
        self.save(&content, &target).map_err(|error| {
            let (kind, at) = (&self.kind, target.display());
            tracing::error!(target: TARGET, "saving {kind} {shown} to {at} failed: {error}");
            PictureError(format!("{shown}: {error}"))
        })?;
        tracing::debug!(target: TARGET, "saved {} {shown} ({} bytes)", self.kind, content.len());
        Ok(())
    }

    fn local_path(&self, url: &str) -> Option<PathBuf> {
        let path = self.path_for(url);
        if !path.is_file() {
            return None;
        }
        Some(resolved_or_kept(std::fs::canonicalize(&path), path))
    }

    /// One file at a time on the caller's thread (a background lookup), checking `stop` before each.
    fn remove_others(&self, clearing: &Clearing<'_>) -> Removed {
        let mut done = Removed::default();
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return done,
            Err(error) => {
                let at = self.dir.display();
                tracing::error!(target: TARGET, "the {}s in {at} can't be listed: {error}", self.kind);
                done.failed += 1;
                return done;
            }
        };
        let kept: HashSet<String> = clearing.kept.iter().map(|url| file_name(url)).collect();
        for entry in entries {
            if clearing.stop.is_set() {
                tracing::info!(target: TARGET, "deleting old {}s stopped after {}", self.kind, done.removed);
                break;
            }
            match entry.and_then(|entry| unshown(&entry, &kept, clearing)) {
                Ok(None) => {}
                Ok(Some(path)) => self.delete(&path, &mut done),
                Err(error) => {
                    // kept: what it is or how old can't be told
                    tracing::warn!(target: TARGET, "a {} in {} can't be read: {error}", self.kind, self.dir.display());
                    done.failed += 1;
                }
            }
        }
        done
    }
}

/// `entry`'s path when it is the copy of a picture not kept, saved before the kept ones were listed.
fn unshown(
    entry: &DirEntry,
    kept: &HashSet<String>,
    clearing: &Clearing<'_>,
) -> std::io::Result<Option<PathBuf>> {
    let name = entry.file_name();
    let Some(name) = name.to_str().filter(|name| is_file_name(name)) else {
        return Ok(None);
    };
    if kept.contains(name) {
        return Ok(None);
    }
    let saved = entry.metadata()?.modified()?;
    Ok((saved < clearing.since).then(|| entry.path()))
}

impl HttpPictureFiles {
    fn delete(&self, path: &Path, done: &mut Removed) {
        match std::fs::remove_file(path) {
            Ok(()) => done.removed += 1,
            Err(error) => {
                tracing::warn!(target: TARGET, "{} {} could not be deleted: {error}", self.kind, path.display());
                done.failed += 1;
            }
        }
    }
}

/// `path` with its links and junctions followed, as Python's `Path.resolve()` gives it (no `\\?\` prefix); its
/// absolute form (with a warning) when they can't be followed.
pub(crate) fn resolved_or_kept(resolved: std::io::Result<PathBuf>, path: PathBuf) -> PathBuf {
    match resolved {
        Ok(resolved) => without_verbatim(resolved),
        Err(error) => {
            let at = path.display();
            tracing::warn!(target: TARGET, "{at} kept as it is, its links can't be followed: {error}");
            absolute_or_kept(std::path::absolute(&path), path)
        }
    }
}

/// `path` without the `\\?\` prefix Windows puts on a resolved path: `\\?\C:\x` is `C:\x` and
/// `\\?\UNC\host\share` is `\\host\share`, as Python's `resolve()` writes them. Any other path is kept.
pub(crate) fn without_verbatim(path: PathBuf) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path;
    };
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{share}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

/// The absolute form of `path`, or `path` itself (with a warning) when the working folder can't be read.
pub(crate) fn absolute_or_kept(absolute: std::io::Result<PathBuf>, path: PathBuf) -> PathBuf {
    absolute.unwrap_or_else(|error| {
        let at = path.display();
        tracing::warn!(target: TARGET, "{at} kept relative, the working folder is unknown: {error}");
        path
    })
}
