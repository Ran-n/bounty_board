/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.196286
+ Revised: 	2026/12/22 15:52:38.697406
*/

//! In-memory fakes of this crate's ports (`tests/fakes.py`'s part for the updates), for the tests of this crate
//! and the crates above it (feature `test-support`).

mod install;

pub use install::{FakeUpdateDownloader, FakeUpdateInstaller, Gate, Outcome, fake_prepared};

use crate::{
    names::{TARGET, asset_name, checksum_name, signature_name},
    ports::ReleaseFeed,
    release::Release,
    version::parse_version,
};
use bounty_board_core::SourceError;
use std::sync::{
    Mutex, MutexGuard, PoisonError,
    atomic::{AtomicUsize, Ordering},
};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A release's page.
pub fn release_page(version: &str) -> String {
    format!("https://example.test/releases/v{version}")
}

/// Where a release's build is published.
pub fn release_binary(version: &str) -> String {
    format!(
        "https://example.test/download/v{version}/{}",
        asset_name(version, TARGET)
    )
}

/// A published release with its build, `.b3` and `.minisig`.
pub fn release(version: &str) -> Release {
    release_with(version, Files::Signed)
}

/// Which of its files a fake release carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Files {
    /// The build, its `.b3` and its `.minisig`.
    Signed,
    /// The build and its `.b3`, no signature.
    Unsigned,
    /// None.
    None,
}

/// A published release carrying `files`.
pub fn release_with(version: &str, files: Files) -> Release {
    let mut release = Release::bare(
        parse_version(version).expect("a test release's version"),
        release_page(version),
    );
    if files != Files::None {
        let binary = release_binary(version);
        release.checksum_url = Some(checksum_name(&binary));
        release.signature_url = (files == Files::Signed).then(|| signature_name(&binary));
        release.binary_url = Some(binary);
    }
    release
}

/// Answers `result` (a release, or an error) and counts the calls.
pub struct FakeReleaseFeed {
    pub name: &'static str,
    pub result: Mutex<Result<Release, SourceError>>,
    pub calls: AtomicUsize,
}

impl FakeReleaseFeed {
    pub fn new(result: Result<Release, SourceError>) -> Self {
        Self {
            name: "GitHub",
            result: Mutex::new(result),
            calls: AtomicUsize::new(0),
        }
    }

    pub fn answering(release: Release) -> Self {
        Self::new(Ok(release))
    }

    pub fn set(&self, result: Result<Release, SourceError>) {
        *locked(&self.result) = result;
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl ReleaseFeed for FakeReleaseFeed {
    fn name(&self) -> &'static str {
        self.name
    }

    fn latest(&self) -> Result<Release, SourceError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        locked(&self.result).clone()
    }
}
