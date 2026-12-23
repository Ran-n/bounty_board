/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:47.936884
+ Revised: 	2026/12/23 17:22:59.036042
*/

//! Downloading a release's build and proving it is the one the release published (`adapters/update_download.py`,
//! with the in-app updater standard's minisign proof): in this order, each step only once the one before it
//! worked, with nothing partial left behind when one fails.
//!
//! 1. The `.b3` file (`b3sum` format: `<64 hex digits>  <name>`) is read first, so a release without a readable
//!    checksum is refused before anything big is downloaded.
//! 2. The `.minisig` must be signed by a trusted release key, with the trusted comment naming this version, this
//!    file and that checksum. A release without one, an unreadable one, or one that doesn't verify is refused
//!    (`Unsigned`) before the build is requested at all.
//! 3. The build streams into a temporary `bounty-board-update-*` file in 64 KiB chunks, hashed on the way;
//!    quitting the app stops it, and so do a size past [`MAX_DOWNLOAD`] and [`MAX_DOWNLOAD_TIME`].
//! 4. Its BLAKE3 hash must match the checksum, the signature must cover its bytes, and it must be a Windows
//!    program; only then is it kept, as `bounty-board.exe` in the version's folder, with the `.b3` line and the
//!    `.minisig` beside it ([`CHECKSUM_KEPT`], [`SIGNATURE_KEPT`]), so it is proven again before it is used.

mod kept;
mod proof;
mod transfer;

pub use kept::{CHECKSUM_KEPT, SIGNATURE_KEPT, prove_copy};

use crate::{
    names::TARGET,
    ports::{UpdateDownloader, UpdateError, UpdateProblem, Watch},
    release::Release,
};
use std::{
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

const LOG: &str = "bounty_board::update";
/// Larger than any build will be; stops a bad server from filling the disk.
pub const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;
/// A server that keeps trickling bytes is given up on after this long.
pub const MAX_DOWNLOAD_TIME: Duration = Duration::from_secs(30 * 60);
/// A `.b3` or `.minisig` is a few lines of text: an answer longer than this is not one, and is read no further.
pub const MAX_SMALL_BYTES: u64 = 4096;
/// How much of the build is read at a time.
pub const CHUNK: usize = 64 * 1024;
/// Every temporary download starts with this, so leftovers can be told from anything else.
pub const PREFIX: &str = "bounty-board-update-";

/// A file's body as the server sends it.
pub struct Body {
    /// Its size as sent, when that is also what the reader gives (no compression on the way).
    pub length: Option<u64>,
    pub reader: Box<dyn Read + Send>,
}

/// A file that couldn't be read; the text names the address (without its query) and why.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct FetchError(pub String);

/// Port: the release's files, read over the network (`platform/releases`).
pub trait ReleaseFiles: Send + Sync {
    /// The file at `url`, its answer checked (a status outside 2xx is a [`FetchError`]), its body still to read.
    fn open(&self, url: &str) -> Result<Body, FetchError>;

    /// `url` as it may be shown in a log line or an error (no query, no user info).
    fn shown(&self, url: &str) -> String;
}

/// The [`UpdateDownloader`] that proves each build before keeping it.
pub struct VerifiedDownloader<F> {
    files: F,
    keys: Vec<String>,
    limit: u64,
    time_limit: Duration,
}

impl<F: ReleaseFiles> VerifiedDownloader<F> {
    /// Reads through `files`; a build must be signed by one of `keys` (hex public keys).
    pub fn new(files: F, keys: Vec<String>) -> Self {
        Self {
            files,
            keys,
            limit: MAX_DOWNLOAD,
            time_limit: MAX_DOWNLOAD_TIME,
        }
    }

    /// The same with other limits on a download's size and time (tests).
    pub fn with_limits(mut self, bytes: u64, time: Duration) -> Self {
        self.limit = bytes;
        self.time_limit = time;
        self
    }

    pub fn files(&self) -> &F {
        &self.files
    }
}

impl<F: ReleaseFiles> VerifiedDownloader<F> {
    /// Checks a prepared `program` of `version` again against the proof kept beside it, just before it is used.
    pub fn recheck(&self, version: &str, program: &Path) -> Result<(), UpdateError> {
        kept::recheck(&self.keys, version, program)
    }
}

impl<F: ReleaseFiles> UpdateDownloader for VerifiedDownloader<F> {
    fn download(
        &self,
        release: &Release,
        target_dir: &Path,
        watch: Watch<'_>,
    ) -> Result<PathBuf, UpdateError> {
        let proving = Proving {
            files: &self.files,
            keys: &self.keys,
            limit: self.limit,
            time_limit: self.time_limit,
        };
        proving.download(release, target_dir, watch)
    }

    fn recheck(&self, version: &str, program: &Path) -> Result<(), UpdateError> {
        VerifiedDownloader::recheck(self, version, program)
    }
}

/// One downloader's files, keys and limits, whatever reads the files: the steps are compiled once.
struct Proving<'a> {
    files: &'a dyn ReleaseFiles,
    keys: &'a [String],
    limit: u64,
    time_limit: Duration,
}

impl Proving<'_> {
    fn download(
        &self,
        release: &Release,
        target_dir: &Path,
        watch: Watch<'_>,
    ) -> Result<PathBuf, UpdateError> {
        let (Some(binary), Some(checksum)) = (&release.binary_url, &release.checksum_url) else {
            let detail = format!(
                "release {} has no Windows build or checksum",
                release.version
            );
            return Err(UpdateError::new(UpdateProblem::Unreachable, detail));
        };
        let name = release.build.asset(&release.version, TARGET);
        let expected = proof::expected_hash(self.files, checksum)?;
        let vouched = proof::check_signature(self.files, release, self.keys, expected)?;
        let transfer = transfer::Transfer {
            files: self.files,
            name: &name,
            limit: self.limit,
            time_limit: self.time_limit,
        };
        let (file, hashes) = transfer.save(binary, target_dir, watch)?;
        proof::verify(release, &name, &vouched, &hashes)?;
        let program = transfer::keep(file, &target_dir.join(release.build.kept()), &name)?;
        // A program without its proof would be refused at its next use: it isn't kept either.
        kept::keep_proof(&program, &name, &vouched).inspect_err(|_| {
            if let Err(failure) = std::fs::remove_file(&program) {
                tracing::warn!(target: LOG, "could not delete {}: {failure}", program.display());
            }
        })?;
        Ok(program)
    }
}
