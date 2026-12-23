/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.565040
+ Revised: 	2026/12/23 15:00:21.465421
*/

//! Which release build this is, and what a release's files are called: the one definition of the naming, shared
//! by the release workflow (through `bounty-board-asset-name`), the signing tool and the updater, so they can't
//! drift apart.
//!
//! Release builds are compiled with `BOUNTY_BOARD_RELEASE_TARGET=windows-x86_64`. Any other build (a developer's
//! `cargo run`, a copy someone built themselves) has no target: it is a build from source, which has no folder
//! to replace and never installs an update.
//!
//! Two sets of names are published while the bridge from the Python app lasts (docs/rust-rewrite.md, "Bridge
//! from the Python updater"): this app's portable executable and installer, each with a `.b3` and a `.minisig`,
//! and the zip 0.x copies download (`bounty-board-<version>-windows.zip`, holding the one executable), with its
//! `.b3` and a `.sig` in the 0.x format.

use std::{fmt::Display, path::Path, sync::Once};

/// The one target a release carries a build for.
pub const TARGET: &str = "windows-x86_64";
/// Every target a release carries a build for, as `<os>-<arch>`.
pub const TARGETS: [&str; 1] = [TARGET];
/// The executable's file name, in an install and inside the bridge zip.
pub const EXECUTABLE: &str = "bounty-board.exe";
/// What a prepared setup is kept as, in its version's folder of the updates folder.
pub const SETUP_KEPT: &str = "bounty-board-setup.exe";
/// The variable a release build is compiled with, and that debug builds also read at run time.
pub const RELEASE_TARGET_ENV: &str = "BOUNTY_BOARD_RELEASE_TARGET";

const TARGET_LOG: &str = "bounty_board::update";

/// The target this binary was released for, or `None` for a build from source. Debug builds also read
/// [`RELEASE_TARGET_ENV`] at run time, so tests can act as a release build; a release build only trusts what it
/// was compiled with.
pub fn release_target() -> Option<&'static str> {
    known_target(option_env!("BOUNTY_BOARD_RELEASE_TARGET")).or_else(|| {
        let value = std::env::var(RELEASE_TARGET_ENV)
            .ok()
            .filter(|_| cfg!(debug_assertions))?;
        let found = TARGETS.iter().copied().find(|target| *target == value);
        if found.is_none() && !value.is_empty() {
            static WARNED: Once = Once::new();
            WARNED.call_once(|| {
                tracing::warn!(target: TARGET_LOG, "unknown {RELEASE_TARGET_ENV} {value:?} at run time: treating this as a build from source");
            });
        }
        found
    })
}

/// `value` when it names a supported target; an unknown one is logged once and counts as none.
pub fn known_target(value: Option<&'static str>) -> Option<&'static str> {
    let value = value.filter(|value| !value.is_empty())?;
    if TARGETS.contains(&value) {
        return Some(value);
    }
    static WARNED: Once = Once::new();
    WARNED.call_once(|| {
        tracing::warn!(target: TARGET_LOG, "unknown {RELEASE_TARGET_ENV} {value:?}: treating this as a build from source");
    });
    None
}

/// The running version, from `Cargo.toml`.
pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The portable executable of `version` for `target`: what a portable copy's updater downloads.
pub fn asset_name(version: impl Display, target: &str) -> String {
    format!("bounty-board-{version}-{target}-portable.exe")
}

/// Which of a release's builds a copy takes: the portable program it swaps in itself, or the setup an installed copy
/// runs, so the update leaves it as a fresh install of the new version would.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Build {
    #[default]
    Portable,
    Setup,
}

impl Build {
    /// The release's file of this build of `version` for `target`.
    pub fn asset(self, version: impl Display, target: &str) -> String {
        match self {
            Self::Portable => asset_name(version, target),
            Self::Setup => installer_name(version, target),
        }
    }

    /// What it is kept as once downloaded and proven, in its version's folder.
    pub fn kept(self) -> &'static str {
        match self {
            Self::Portable => EXECUTABLE,
            Self::Setup => SETUP_KEPT,
        }
    }

    /// The build a kept file is, by its name ([`kept`](Self::kept)): only [`SETUP_KEPT`] is a setup.
    pub fn of_kept(file: &Path) -> Self {
        if file.file_name().is_some_and(|name| name == SETUP_KEPT) {
            Self::Setup
        } else {
            Self::Portable
        }
    }
}

/// The installer of `version` for `target`.
pub fn installer_name(version: impl Display, target: &str) -> String {
    format!("bounty-board-{version}-{target}-setup.exe")
}

/// The zip 0.x copies download and unpack (`adapters/github_releases.py`'s `zip_name`): a bridge file.
pub fn bridge_zip_name(version: impl Display) -> String {
    format!("bounty-board-{version}-windows.zip")
}

/// The checksum file published next to `asset` (one `b3sum` line).
pub fn checksum_name(asset: &str) -> String {
    format!("{asset}.b3")
}

/// The signature file published next to `asset`, in minisign's format.
pub fn signature_name(asset: &str) -> String {
    format!("{asset}.minisig")
}

/// The signature 0.x copies look for next to the bridge zip, in their own format.
pub fn bridge_signature_name(asset: &str) -> String {
    format!("{asset}.sig")
}

/// Whether `asset` is a bridge file, signed in the 0.x format (a `.zip`), rather than in minisign's.
pub fn is_bridge_asset(asset: &str) -> bool {
    asset.ends_with(".zip")
}

/// Every file a release of `version` carries, without its checksums and signatures: what is signed.
pub fn release_assets(version: impl Display) -> Vec<String> {
    let version = version.to_string();
    TARGETS
        .iter()
        .flat_map(|target| {
            [
                asset_name(&version, target),
                installer_name(&version, target),
            ]
        })
        .chain([bridge_zip_name(&version)])
        .collect()
}

/// Every file a release of `version` must carry before it is published: each asset with its `.b3`, the new ones
/// with their `.minisig`, the bridge zip with its 0.x `.sig`.
pub fn published_files(version: impl Display) -> Vec<String> {
    release_assets(version)
        .into_iter()
        .flat_map(|asset| {
            let signature = if is_bridge_asset(&asset) {
                bridge_signature_name(&asset)
            } else {
                signature_name(&asset)
            };
            [checksum_name(&asset), signature, asset]
        })
        .collect()
}
