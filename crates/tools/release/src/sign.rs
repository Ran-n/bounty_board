/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:55.537010
+ Revised: 	2026/12/15 20:49:55.537010
*/

//! `bounty-board-sign`: signing release assets, so the updater can tell the maintainer's files from anyone else's.
//!
//! - `keygen <secret-file>` makes a new release key and prints its public half.
//! - `public <secret-file>` prints the public half of a release key: in hex, as the app is built with it, and in
//!   the form `minisign -P` takes.
//! - `sign <secret-file> <asset>...` writes `<asset>.b3` and `<asset>.minisig` beside the portable executable and
//!   the installer.
//! - `sign-bridge <0.x-key-file> <zip>` writes the bridge zip's `.b3` and the `.sig` 0.x copies check, with the
//!   old Ed25519 key (base64url).
//! - `verify <asset>...` checks each asset's `.b3` and signature against the keys the app is built with (the
//!   bridge zip against the 0.x copies' key).
//! - `keys` prints the keys the app is built with, as `minisign -P` takes them.
//!
//! `<secret-file>` may be `-`: in a terminal the key is asked for and pasted without being shown (copy it from the
//! password manager); otherwise it is read from standard input, for a password manager's command line to pipe in.
//! An asset is signed as this checkout's version, so run it from the tag being released.

use crate::{
    assets::{Trusted, sign_asset, sign_bridge, verify_asset},
    bridge::BridgeVerifier,
    keys,
};
use bounty_board_update::signature::RELEASE_KEYS;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "Usage:
  bounty-board-sign keygen <secret-file>
  bounty-board-sign public <secret-file>
  bounty-board-sign sign <secret-file> <asset>...
  bounty-board-sign sign-bridge <0.x-key-file> <zip>...
  bounty-board-sign verify <asset>...
  bounty-board-sign keys
<secret-file> may be - to paste the key unseen, or to pipe it in.";

/// Runs the command `arguments` name; what it prints, or why it failed.
pub fn run(arguments: &[&str]) -> Result<String, String> {
    match arguments {
        ["keygen", secret] => keys::keygen(Path::new(secret)),
        ["public", secret] => keys::public(&keys::read_secret(Path::new(secret))?),
        ["sign", secret, assets @ ..] if !assets.is_empty() => {
            let secret = keys::read_secret(Path::new(secret))?;
            written(assets, |asset| sign_asset(&secret, asset))
        }
        ["sign-bridge", secret, assets @ ..] if !assets.is_empty() => {
            let secret = keys::read_secret(Path::new(secret))?;
            written(assets, |asset| sign_bridge(&secret, asset))
        }
        ["verify", assets @ ..] if !assets.is_empty() => {
            let bridge = BridgeVerifier::pinned();
            let trusted = Trusted {
                release: RELEASE_KEYS,
                bridge: &bridge,
            };
            verified(assets, &trusted)
        }
        ["keys"] => keys::keys(),
        _ => Err(USAGE.to_owned()),
    }
}

/// Signs every asset with `sign`, stopping at the first that fails; the files written, one per line.
fn written(
    assets: &[&str],
    sign: impl Fn(&Path) -> Result<Vec<PathBuf>, String>,
) -> Result<String, String> {
    let mut lines = Vec::new();
    for asset in assets {
        lines.extend(
            sign(Path::new(asset))?
                .iter()
                .map(|path| path.display().to_string()),
        );
    }
    Ok(lines.join("\n"))
}

/// Checks every asset against `trusted`, stopping at the first that fails.
pub fn verified(assets: &[&str], trusted: &Trusted<'_>) -> Result<String, String> {
    let mut lines = Vec::new();
    for asset in assets {
        verify_asset(Path::new(asset), trusted)?;
        lines.push(format!(
            "{asset}: signed with one of Bounty Board's release keys"
        ));
    }
    Ok(lines.join("\n"))
}
