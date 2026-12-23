/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.718975
+ Revised: 	2026/12/23 07:59:07.445187
*/

//! A published release and which one, if any, is worth offering to the user (the Python app's
//! `domain/updates.py`).

use crate::{
    names::Build,
    version::{Version, version_or_none},
};

/// A published release: its page (the release notes) and, when it has them, this system's build, its checksum
/// and its signature (`.b3` and `.minisig`; a release without all three is never offered).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub page_url: String,
    /// Which build the files below are: the portable executable, or the setup an installed copy takes.
    pub build: Build,
    /// That build for this system (`bounty-board-<version>-windows-x86_64-portable.exe` or `-setup.exe`).
    pub binary_url: Option<String>,
    /// Its BLAKE3 checksum file (`.b3`).
    pub checksum_url: Option<String>,
    /// Its signature in minisign's format (`.minisig`), checked before the binary is downloaded.
    pub signature_url: Option<String>,
}

impl Release {
    /// A release with no files: only its version and page.
    pub fn bare(version: Version, page_url: impl Into<String>) -> Self {
        Self {
            version,
            page_url: page_url.into(),
            build: Build::Portable,
            binary_url: None,
            checksum_url: None,
            signature_url: None,
        }
    }

    /// Whether it carries everything an install needs: the binary, its BLAKE3 file and the signature (checked
    /// before the binary is downloaded). A release nobody signed is never offered.
    pub fn installable(&self) -> bool {
        self.binary_url.is_some() && self.checksum_url.is_some() && self.signature_url.is_some()
    }
}

/// What the latest release means for the running copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseState {
    /// Not newer than the running version.
    UpToDate,
    /// Newer, but not newer than the version the user skipped (whatever its files).
    Skipped,
    /// Newer, but missing the binary, its `.b3` or its signature: announced, never offered.
    NoBuild,
    Available,
}

/// Where `latest` stands against the running version (any release is newer when that is unknown), the skipped
/// one and its own files.
pub fn release_state(current: Option<&Version>, latest: &Release, skipped: &str) -> ReleaseState {
    if current.is_some_and(|current| latest.version <= *current) {
        return ReleaseState::UpToDate;
    }
    if version_or_none(skipped).is_some_and(|passed| latest.version <= passed) {
        return ReleaseState::Skipped;
    }
    if latest.installable() {
        ReleaseState::Available
    } else {
        ReleaseState::NoBuild
    }
}

/// `latest` when it is newer than the running version and the skipped one and carries a signed build; else
/// `None`.
pub fn update_to_offer<'a>(
    current: Option<&Version>,
    latest: &'a Release,
    skipped: &str,
) -> Option<&'a Release> {
    (release_state(current, latest, skipped) == ReleaseState::Available).then_some(latest)
}
