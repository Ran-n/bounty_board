/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:00.521290
+ Revised: 	2026/12/22 12:14:01.272932
*/

//! Local copies of pictures from the official site (prizes, products), so they show without it.
//!
//! [`SavedPictures::fill_missing`] downloads the pictures a [`WantedPictures`] wants that have no copy yet, as a
//! background lookup after each check; [`SavedPictures::image`] gives the window the saved copy when there is
//! one, else the URL. Downloads run side by side ([`DOWNLOADS_AT_ONCE`], or as many as
//! [`SavedPictures::with_downloads_at_once`] says). Saved copies stay, so pictures are viewable offline and after
//! the site drops them; only [`SavedPictures::clear_out`] deletes those of a kind that nothing shows any more (the
//! product pictures, whose addresses change with every check).

use crate::fan_out::{Plan, fan_out};
use crate::stop::StopSignal;
use crate::store::StoreError;
use std::{path::PathBuf, sync::Arc, time::SystemTime};

const TARGET: &str = "bounty_board::pictures";

/// Pictures come from the official site's CDN, which takes this many at once without complaint.
pub const DOWNLOADS_AT_ONCE: usize = 8;

/// A picture could not be downloaded or saved; the detail is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PictureError(pub String);

/// Port: the local copies of pictures.
pub trait PictureFiles: Send + Sync {
    fn has(&self, url: &str) -> bool;

    /// Saves the picture at `url` (the adapter logs a failure).
    fn download(&self, url: &str) -> Result<(), PictureError>;

    /// Where the saved picture is (an absolute path the window can load), or `None` when there is none. A path
    /// rather than the bytes: the window reads the file itself, so a tab of many pictures doesn't send every one
    /// of them through the app.
    fn local_path(&self, url: &str) -> Option<PathBuf>;

    /// Deletes the saved copies of every picture but those of `clearing.kept`, until `clearing.stop` is set. A copy
    /// saved since `clearing.since` stays, and so does a file that is no picture's copy (a download being written).
    /// The adapter logs every copy it could not delete. Folders that keep no files of their own delete nothing.
    fn remove_others(&self, clearing: &Clearing<'_>) -> Removed {
        let _ = clearing;
        Removed::default()
    }
}

/// What [`PictureFiles::remove_others`] is to keep.
#[derive(Debug, Clone, Copy)]
pub struct Clearing<'a> {
    /// The addresses of the pictures still shown.
    pub kept: &'a [String],
    /// When the kept ones were listed: a copy saved since then may be one they don't name yet.
    pub since: SystemTime,
    pub stop: &'a StopSignal,
}

/// What a clear-out of saved copies did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Removed {
    pub removed: usize,
    /// Copies that could not be deleted (each logged by the adapter).
    pub failed: usize,
}

/// Port: a picture read from its address, for the window to show while it has no saved copy. It is kept nowhere.
pub trait PictureReader: Send + Sync {
    /// The picture's bytes (the adapter logs a failure). It waits on the network: never on the UI thread.
    fn read(&self, url: &str) -> Result<Vec<u8>, PictureError>;
}

/// What the window shows for a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSource {
    /// The saved copy.
    File(PathBuf),
    /// No copy yet: the picture's address, read through [`PictureReader`].
    Url(String),
}

/// The local copies of one kind of picture.
#[derive(Clone)]
pub struct SavedPictures {
    files: Arc<dyn PictureFiles>,
    kind: &'static str,
    downloads_at_once: usize,
}

impl SavedPictures {
    /// `kind` names the pictures in the log ("prize", "product").
    pub fn new(files: Arc<dyn PictureFiles>, kind: &'static str) -> Self {
        Self {
            files,
            kind,
            downloads_at_once: DOWNLOADS_AT_ONCE,
        }
    }

    /// The same pictures, downloaded at most `count` at a time (0 counts as 1, as any fan-out's workers).
    #[must_use]
    pub fn with_downloads_at_once(mut self, count: usize) -> Self {
        self.downloads_at_once = count;
        self
    }

    /// Downloads every picture `wanted` names without a local copy; returns how many were saved.
    pub fn fill_missing(
        &self,
        wanted: &dyn WantedPictures,
        stop: &StopSignal,
    ) -> Result<usize, StoreError> {
        Ok(self.save(wanted.wanted()?, Some(stop)))
    }

    /// Downloads those of `urls` without a local copy, until `stop` is set; returns how many were saved. A failed
    /// download ([`PictureError`]) is logged by the adapter and skipped: the next check tries again. A bug (a panic
    /// in [`PictureFiles::download`]) is raised again here, once the downloads already queued have run, as the
    /// Python app raised any other failure out of `save`.
    pub fn save(&self, urls: impl IntoIterator<Item = String>, stop: Option<&StopSignal>) -> usize {
        let mut missing: Vec<String> = Vec::new();
        for url in urls {
            if !missing.contains(&url) && !self.files.has(&url) {
                missing.push(url);
            }
        }
        let total = missing.len();
        let name = format!("{}-picture", self.kind);
        let plan = Plan {
            workers: self.downloads_at_once,
            name: &name,
            stop,
        };
        let (tried, saved) = fan_out(
            missing,
            |url| self.files.download(url),
            &plan,
            |outcomes| {
                outcomes.fold((0, 0), |(tried, saved), outcome| {
                    // `into_result` raises a bug again; a picture's own failure is only skipped.
                    (
                        tried + 1,
                        saved + usize::from(outcome.into_result().is_ok()),
                    )
                })
            },
        );
        if tried < total {
            tracing::info!(target: TARGET, "{} picture downloads interrupted after {saved}", self.kind);
        }
        if saved > 0 {
            tracing::info!(target: TARGET, "saved {saved} {} picture(s)", self.kind);
        }
        saved
    }

    /// Deletes the saved copies of every picture but `clearing.kept`'s (see [`PictureFiles::remove_others`]); how
    /// many went. An empty `kept` deletes nothing: a list that came back empty is no reason to drop every picture.
    pub fn clear_out(&self, clearing: &Clearing<'_>) -> usize {
        if clearing.kept.is_empty() {
            tracing::debug!(target: TARGET, "no {} picture is shown: none deleted", self.kind);
            return 0;
        }
        let Removed { removed, failed } = self.files.remove_others(clearing);
        if removed > 0 {
            tracing::info!(target: TARGET, "deleted {removed} {} picture(s) no longer shown", self.kind);
        } else {
            tracing::debug!(target: TARGET, "no {} picture to delete", self.kind);
        }
        if failed > 0 {
            tracing::warn!(target: TARGET, "{failed} {} picture(s) no longer shown could not be deleted", self.kind);
        }
        removed
    }

    pub fn has(&self, url: &str) -> bool {
        self.files.has(url)
    }

    /// What to show for `url`: the saved copy when there is one, else the URL itself.
    pub fn image(&self, url: &str) -> ImageSource {
        self.files
            .local_path(url)
            .map_or_else(|| ImageSource::Url(url.to_owned()), ImageSource::File)
    }
}

/// Which pictures of a kind are worth a local copy (the prizes', the products').
pub trait WantedPictures {
    /// Every picture worth a local copy, saved or not.
    fn wanted(&self) -> Result<Vec<String>, StoreError>;
}
