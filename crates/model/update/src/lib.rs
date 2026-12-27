/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.465631
+ Revised: 	2026/12/27 12:16:09.917969
*/

//! Signed self-updates (`domain/updates.py`, `application/updates.py`, `application/ports/updates.py`, and the
//! in-app updater standard's rules from Orin's `orin-update`): which release is newer and worth offering, the
//! minisign signature and BLAKE3 proof before anything is used, asking every forge at once, and the steps of an
//! install, behind the `ReleaseFeed`, `UpdateDownloader` (through [`download::ReleaseFiles`]) and
//! `UpdateInstaller` ports that `platform/releases` and `platform/windows` implement.
//!
//! Log lines go to the `bounty_board::update` target.

pub mod checker;
pub mod download;
pub mod feeds;
pub mod install;
pub mod names;
pub mod notice;
pub mod ports;
pub mod release;
pub mod signature;
pub mod version;
pub mod watch;
pub mod wording;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use checker::{UPDATE_CHECK_EVERY, UPDATE_RETRY_AFTER, UpdateChecker, UpdateStatus};
pub use download::{Body, FetchError, ReleaseFiles, VerifiedDownloader};
pub use feeds::Forges;
pub use install::{FailedUpdate, InstallPhase, InstallState, UpdateInstall};
pub use notice::{Action, HeaderNotice, Installing, Primary, Tone, UpdateWords};
pub use ports::{
    FolderAccess, Progress, ReleaseFeed, Reopen, UpdateDownloader, UpdateError, UpdateInstaller,
    UpdateProblem, Watch,
};
pub use release::{Release, ReleaseState, release_state, update_to_offer};
pub use version::{NotAVersion, Part, Version, parse_version, version_or_none};
pub use watch::UpdateWatch;
pub use wording::problem_text;
