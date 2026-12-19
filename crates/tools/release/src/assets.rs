/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.757834
+ Revised: 	2026/12/15 20:49:54.757834
*/

//! Signing a release asset and checking what is beside one.
//!
//! Every asset gets its `.b3` (one `b3sum` line). The portable executable and the installer get a `.minisig`
//! made with the release key, which the updater checks; the bridge zip gets the `.sig` 0.x copies check, made
//! with the old Ed25519 key ([`crate::bridge`]). Each is signed as this checkout's version, so only this
//! version's exact file names are taken.

use crate::{
    bridge::{BridgeVerifier, signature_file},
    files::{read_beside, write_all_beside},
    reason,
};
use bounty_board_clavren::keys::private_key;
use bounty_board_update::{
    names::{
        bridge_signature_name, checksum_name, current_version, is_bridge_asset, release_assets,
        signature_name,
    },
    signature::{
        SignatureError,
        hashes::{FileHasher, Hashes},
        minisign, sign_release,
    },
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// What a signature of an asset covers: its file name, checked to be one of this version's, and its hashes.
struct Signed {
    name: String,
    hashes: Hashes,
}

/// Which signature an asset carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The portable executable or the installer: a `.minisig`.
    Release,
    /// The zip for 0.x copies: their `.sig`.
    Bridge,
}

fn kind(name: &str) -> Kind {
    if is_bridge_asset(name) {
        Kind::Bridge
    } else {
        Kind::Release
    }
}

fn signed(asset: &Path) -> Result<Signed, String> {
    let name = asset
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{} has no usable file name", asset.display()))?;
    let version = current_version();
    // The exact names, so a `.b3`, a signature or another version that merely starts the same is never vouched for.
    if !release_assets(version).iter().any(|known| known == name) {
        return Err(format!(
            "{name} isn't an asset of Bounty Board {version}, the version of this checkout"
        ));
    }
    let unreadable = |error| format!("{} couldn't be read: {error}", asset.display());
    let mut hasher = FileHasher::default();
    let mut file = fs::File::open(asset).map_err(unreadable)?;
    std::io::copy(&mut file, &mut hasher).map_err(unreadable)?;
    Ok(Signed {
        name: name.to_owned(),
        hashes: hasher.finish(),
    })
}

impl Signed {
    /// The `.b3` line, as `b3sum` writes it.
    fn checksum_line(&self) -> String {
        format!("{}  {}\n", self.hashes.checksum, self.name)
    }
}

/// Why nothing was signed: the key is the only thing signing can refuse, and one bad key signs no asset at all.
fn unsigned(error: SignatureError) -> String {
    format!("{}; nothing was signed", reason(error))
}

/// Writes `asset`'s `.b3` and `.minisig` with the release key `secret` (hex); the paths written.
pub fn sign_asset(secret: &str, asset: &Path) -> Result<Vec<PathBuf>, String> {
    let signed = signed(asset)?;
    if kind(&signed.name) == Kind::Bridge {
        return Err(format!(
            "{} is the 0.x bridge zip: sign it with `sign-bridge` and the 0.x key",
            signed.name
        ));
    }
    let minisig =
        sign_release(secret, current_version(), &signed.name, &signed.hashes).map_err(unsigned)?;
    write_all_beside(
        asset,
        vec![
            (checksum_name(&signed.name), signed.checksum_line()),
            (signature_name(&signed.name), minisig),
        ],
    )
}

/// Writes the bridge zip's `.b3` and its 0.x `.sig` with the old key `secret` (base64url); the paths written.
pub fn sign_bridge(secret: &str, asset: &Path) -> Result<Vec<PathBuf>, String> {
    let signed = signed(asset)?;
    if kind(&signed.name) != Kind::Bridge {
        return Err(format!(
            "{} isn't the 0.x bridge zip: sign it with `sign`",
            signed.name
        ));
    }
    let key = private_key(secret).map_err(|error| format!("{error}; nothing was signed"))?;
    write_all_beside(
        asset,
        vec![
            (checksum_name(&signed.name), signed.checksum_line()),
            (
                bridge_signature_name(&signed.name),
                signature_file(&key, &signed.hashes.checksum),
            ),
        ],
    )
}

/// The keys an asset is checked against: the release keys (hex) and the 0.x copies' verifier.
pub struct Trusted<'a> {
    pub release: &'a [&'a str],
    pub bridge: &'a BridgeVerifier,
}

/// Checks `asset`'s `.b3` and its signature against `trusted`.
pub fn verify_asset(asset: &Path, trusted: &Trusted<'_>) -> Result<(), String> {
    let signed = signed(asset)?;
    let refused = |why: String| format!("{}: {why}", asset.display());
    let b3 = read_beside(asset, &checksum_name(&signed.name))?;
    if String::from_utf8_lossy(&b3) != signed.checksum_line() {
        return Err(refused(format!(
            "its {} doesn't match it",
            checksum_name(&signed.name)
        )));
    }
    match kind(&signed.name) {
        Kind::Release => {
            let text = read_beside(asset, &signature_name(&signed.name))?;
            let comment =
                minisign::comment(current_version(), &signed.name, &signed.hashes.checksum);
            minisign::accept(trusted.release, &comment, &String::from_utf8_lossy(&text))
                .and_then(|accepted| accepted.verify_file(&signed.hashes.prehash))
                .map_err(|error| {
                    refused(format!(
                        "isn't signed with Bounty Board's release key ({error})"
                    ))
                })
        }
        Kind::Bridge => {
            let text = read_beside(asset, &bridge_signature_name(&signed.name))?;
            let check = trusted.bridge.check(&signed.hashes.checksum, &text);
            check.map_err(|error| {
                refused(format!("isn't signed with the 0.x release key ({error})"))
            })
        }
    }
}
