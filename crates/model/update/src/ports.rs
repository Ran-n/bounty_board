/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.645804
+ Revised: 	2026/12/23 17:35:10.782888
*/

//! Ports: where the app learns about its own new versions, and how it downloads one and swaps it in
//! (`application/ports/updates.py`). `platform/releases` reads the feeds and downloads; `platform/windows`
//! replaces the running program.

use crate::{names::Build, release::Release};
use bounty_board_core::{SourceError, StopSignal};
use std::{
    fmt,
    path::{Path, PathBuf},
};

/// Port: one place releases are published (GitHub, GitLab).
pub trait ReleaseFeed: Send + Sync {
    /// The name the user knows it by, for a failure's text.
    fn name(&self) -> &'static str;

    /// The latest published release (no drafts, no pre-releases). A failure is a [`SourceError`]: unreachable
    /// (offline, a timeout, an HTTP error, the rate limit) or a layout the app doesn't understand (no tag, a tag
    /// that isn't a version, bad JSON); its text is for the log, the user reads `failure_text`.
    fn latest(&self) -> Result<Release, SourceError>;
}

/// What went wrong preparing or installing an update; the UI words each (`settings.updates.problem.*`). The
/// names are the Python app's, which its update helper writes in `updates/result.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpdateProblem {
    /// The download (or its checksum or signature) couldn't be read: offline, a timeout, an HTTP error, cut short.
    Unreachable,
    /// The download doesn't match its BLAKE3 checksum, the checksum file is unreadable, or it is no program.
    Damaged,
    /// The release has no signature, or its signature isn't Bounty Board's: refused before the download.
    Unsigned,
    /// A 0.x zip entry that would land outside its folder (only the 0.x helper reports it).
    Unsafe,
    /// A 0.x zip without `bounty-board.exe` at its top (only the 0.x helper reports it).
    NoExe,
    /// Windows refused to write the download (no space, no permission).
    Disk,
    /// The app's own folder can't be written, so the program can't be replaced.
    NotWritable,
    /// The program couldn't be moved aside: a window or a virus scanner held it.
    Busy,
    /// The new version couldn't be put in place (the old one was put back).
    Copy,
    /// The new version couldn't be started (the old one was put back).
    Start,
    /// The user (or a policy) said no to the administrator rights a protected app folder needs.
    NoPermission,
    /// The new version is in a protected folder, but couldn't be started: only an administrator could put the old
    /// one back, and the next start is the new version's.
    Reopen,
    /// An installed copy's setup stopped before it finished: its note was still there at the next start.
    Setup,
    /// The app is shutting down: the download stopped.
    Cancelled,
    /// A bug stopped the preparation (its details are in the log).
    Unexpected,
}

impl UpdateProblem {
    pub const ALL: [Self; 15] = [
        Self::Unreachable,
        Self::Damaged,
        Self::Unsigned,
        Self::Unsafe,
        Self::NoExe,
        Self::Disk,
        Self::NotWritable,
        Self::Busy,
        Self::Copy,
        Self::Start,
        Self::NoPermission,
        Self::Reopen,
        Self::Setup,
        Self::Cancelled,
        Self::Unexpected,
    ];

    /// The name the Python app gave it (`busy`), as `updates/result.json` holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Unreachable => "unreachable",
            Self::Damaged => "damaged",
            Self::Unsigned => "unsigned",
            Self::Unsafe => "unsafe",
            Self::NoExe => "no_exe",
            Self::Disk => "disk",
            Self::NotWritable => "not_writable",
            Self::Busy => "busy",
            Self::Copy => "copy",
            Self::Start => "start",
            Self::NoPermission => "no_permission",
            Self::Reopen => "reopen",
            Self::Setup => "setup",
            Self::Cancelled => "cancelled",
            Self::Unexpected => "unexpected",
        }
    }

    /// The problem named `name`, if one is.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|problem| problem.name() == name)
    }

    /// The key of its words for the user.
    pub fn key(self) -> String {
        format!("settings.updates.problem.{}", self.name())
    }
}

impl fmt::Display for UpdateProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Preparing or installing an update failed; [`problem`](Self::problem) is what the user reads, the detail is
/// for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{problem}: {detail}")]
pub struct UpdateError {
    pub problem: UpdateProblem,
    pub detail: String,
}

impl UpdateError {
    pub fn new(problem: UpdateProblem, detail: impl Into<String>) -> Self {
        Self {
            problem,
            detail: detail.into(),
        }
    }
}

/// Told the bytes downloaded so far and the total (`None` when the server doesn't say).
pub type Progress<'a> = &'a mut dyn FnMut(u64, Option<u64>);

/// What a running download reports to, and what stops it.
pub struct Watch<'a> {
    pub progress: Progress<'a>,
    pub stop: &'a StopSignal,
}

/// Port: downloading a release's build and proving it is the one the release published.
pub trait UpdateDownloader: Send + Sync {
    /// Downloads `release`'s build into `target_dir`, checks its signature and checksum, and returns the
    /// checked program's path. [`UpdateError`] on any failure, with nothing partial left behind; the watch's
    /// stop ends it.
    fn download(
        &self,
        release: &Release,
        target_dir: &Path,
        watch: Watch<'_>,
    ) -> Result<PathBuf, UpdateError>;

    /// Checks a prepared `program` of `version` again, against the signed proof kept beside it, just before it is
    /// offered or put in place: anything in the updates folder may have changed since. A downloader that keeps no
    /// proof refuses every prepared program.
    fn recheck(&self, version: &str, program: &Path) -> Result<(), UpdateError> {
        let detail = format!(
            "{}: this downloader keeps no proof to check it against ({version})",
            program.display()
        );
        Err(UpdateError::new(UpdateProblem::Unsigned, detail))
    }
}

/// Whether an update can replace what is in a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderAccess {
    /// Files can be created in it.
    Writable,
    /// Windows answered "access denied": an administrator can.
    NeedsAdmin,
    /// It can't be written, for a reason administrator rights don't change (it is gone, a read-only disk).
    Refused,
}

/// How a setup opens the app again once it has ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Reopen {
    #[default]
    Window,
    /// Hidden in the tray, as a start at logon is.
    Tray,
}

/// Port: replacing the running program with a prepared one.
pub trait UpdateInstaller: Send + Sync {
    /// The folder of the release build that is running; `None` for a build from source (nothing to replace).
    fn app_folder(&self) -> Option<PathBuf>;

    /// Which build of a release this copy takes. The portable one by default.
    fn build(&self) -> Build {
        Build::Portable
    }

    /// Whether files can be created in `folder`, or an administrator could.
    fn access(&self, folder: &Path) -> FolderAccess;

    /// What earlier updates moved aside and didn't get to delete (the old program, a 0.x app folder).
    fn leftovers(&self) -> Vec<PathBuf>;

    /// At start, before the clean-up: brings what the system says about this copy up to date with the running
    /// `version` (Windows' list of installed apps). Nothing to do by default.
    fn settle(&self, version: &str) {
        let _ = version;
    }

    /// Whether this is the installer's copy and its setup never ran for `version`, the one running: an older updater
    /// swapped the program alone. Never by default.
    fn swapped(&self, version: &str) -> bool {
        let _ = version;
        false
    }

    /// Runs the running `version`'s own prepared `setup` over this copy, to finish once this process has quit and then
    /// open the app as `reopen` says. By default a copy has none.
    fn catch_up(&self, setup: &Path, version: &str, reopen: Reopen) -> Result<(), UpdateError> {
        let _ = reopen;
        let detail = format!("{}: no setup of {version} to run here", setup.display());
        Err(UpdateError::new(UpdateProblem::Start, detail))
    }

    /// Puts the `prepared` program in place of the one in the app folder `target` and starts it, to take over
    /// once this process has quit, asking Windows for administrator rights when the folder needs them;
    /// [`UpdateError`] (the old version left in place, but for [`UpdateProblem::Reopen`]) when it can't.
    fn start(&self, prepared: &Path, target: &Path, old_version: &str) -> Result<(), UpdateError>;
}
