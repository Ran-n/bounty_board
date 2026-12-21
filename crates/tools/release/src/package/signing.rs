/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.016860
+ Revised: 	2026/12/21 14:32:23.016860
*/

//! The maintainer's step: signing a release build's files with the two release keys, read from the environment, and
//! checking each signature against the keys built into the app. Every key is checked before anything is written,
//! so a missing or wrong one signs nothing; a key is never shown, logged or written anywhere.

use super::{BRIDGE_KEY_ENV, MINISIGN_KEY_ENV, checks::Expect, checks::check_dist};
use crate::{
    assets::{Trusted, sign_asset, sign_bridge},
    bridge::signature_file,
};
use bounty_board_clavren::keys::private_key;
use bounty_board_core::text::strip;
use bounty_board_update::{
    names::{current_version, is_bridge_asset, release_assets},
    signature::public_key,
};
use std::path::{Path, PathBuf};

/// The two keys, read and checked.
struct Keys {
    minisign: String,
    bridge: String,
}

/// Signs the release files in `dist` with the keys `environ` holds, then checks the folder carries every file a
/// release must, each signed with a key in `trusted`; the files written.
pub fn sign_release(
    dist: &Path,
    environ: &dyn Fn(&str) -> Option<String>,
    trusted: &Trusted<'_>,
) -> Result<Vec<PathBuf>, String> {
    let keys = keys(environ, trusted)?;
    let version = current_version();
    let assets: Vec<PathBuf> = release_assets(version)
        .iter()
        .map(|name| dist.join(name))
        .collect();
    if let Some(missing) = assets.iter().find(|asset| !asset.is_file()) {
        return Err(format!(
            "{} not found: build the release first; nothing was signed",
            missing.display()
        ));
    }
    let mut written = Vec::new();
    for asset in &assets {
        let name = asset.file_name().unwrap_or_default().to_string_lossy();
        written.extend(if is_bridge_asset(&name) {
            sign_bridge(&keys.bridge, asset)?
        } else {
            sign_asset(&keys.minisign, asset)?
        });
    }
    check_dist(dist, version, Expect::Signed, trusted)?;
    Ok(written)
}

/// Both keys, each checked to be one the app trusts.
fn keys(environ: &dyn Fn(&str) -> Option<String>, trusted: &Trusted<'_>) -> Result<Keys, String> {
    let minisign = secret(environ, MINISIGN_KEY_ENV)?;
    let bridge = secret(environ, BRIDGE_KEY_ENV)?;
    let public = public_key(&minisign).map_err(|_| {
        format!("{MINISIGN_KEY_ENV} is not a release key (64 hex digits); nothing was signed")
    })?;
    if !trusted.release.contains(&public.as_str()) {
        return Err(not_pinned(MINISIGN_KEY_ENV));
    }
    let old = private_key(&bridge).map_err(|_| {
        format!(
            "{BRIDGE_KEY_ENV} is not an Ed25519 private key (32 bytes, URL-safe base64, no padding); nothing was signed"
        )
    })?;
    // A signature the 0.x copies' check accepts is the proof the key is theirs.
    let probe = "0".repeat(64);
    let made = signature_file(&old, &probe);
    if trusted.bridge.check(&probe, made.as_bytes()).is_err() {
        return Err(not_pinned(BRIDGE_KEY_ENV));
    }
    Ok(Keys { minisign, bridge })
}

/// The key in `name`, without the white space around it; refused when unset or blank.
fn secret(environ: &dyn Fn(&str) -> Option<String>, name: &str) -> Result<String, String> {
    let value = environ(name).unwrap_or_default();
    let key = strip(&value);
    if key.is_empty() {
        return Err(format!(
            "{name} is not set: the release can't be signed without its key; nothing was signed"
        ));
    }
    Ok(key.to_owned())
}

fn not_pinned(name: &str) -> String {
    format!(
        "{name} is not the release key: its public half isn't one built into the app; nothing was signed"
    )
}
