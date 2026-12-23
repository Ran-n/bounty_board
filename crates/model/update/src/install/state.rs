/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.323228
+ Revised: 	2026/12/23 08:43:47.835439
*/

//! Where an install stands, as the window shows it.

use crate::ports::UpdateProblem;
use std::path::PathBuf;

/// A megabyte, the step of the progress shown when the server doesn't say the size.
pub const MB: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InstallPhase {
    #[default]
    Idle,
    CheckingFolder,
    Downloading,
    Ready,
    Failed,
}

impl InstallPhase {
    /// The Python app's name for it, as the log writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::CheckingFolder => "checking-folder",
            Self::Downloading => "downloading",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstallState {
    pub phase: InstallPhase,
    /// The version being prepared, ready, or that failed.
    pub version: String,
    /// Bytes downloaded.
    pub done: u64,
    /// The download's size, when the server said it.
    pub total: Option<u64>,
    /// Ready: the checked new program. Failed with `NotWritable`: the app folder that can't be written.
    pub path: Option<PathBuf>,
    pub problem: Option<UpdateProblem>,
}

impl InstallState {
    pub fn new(phase: InstallPhase, version: impl Into<String>) -> Self {
        Self {
            phase,
            version: version.into(),
            ..Self::default()
        }
    }

    pub fn busy(&self) -> bool {
        matches!(
            self.phase,
            InstallPhase::CheckingFolder | InstallPhase::Downloading
        )
    }

    /// The share downloaded, in whole percent, when the size is known (and not zero).
    pub fn percent(&self) -> Option<u64> {
        self.total
            .filter(|total| *total > 0)
            .map(|total| (self.done.saturating_mul(100) / total).min(100))
    }

    pub fn megabytes(&self) -> u64 {
        self.done / MB
    }
}

/// An install that couldn't finish: the 0.x helper's (`updates/result.json`, the old version put back), or an installed
/// copy's setup that stopped part-way (`updates/setup-note.json`; the detail is its log).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedUpdate {
    pub version: String,
    pub problem: UpdateProblem,
    pub detail: String,
}
