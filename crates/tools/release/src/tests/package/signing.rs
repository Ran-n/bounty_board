/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.542612
+ Revised: 	2026/12/21 14:32:23.542612
*/

//! The maintainer's signing step (`tests/test_build_windows.py`'s signing cases): both keys or nothing, only keys
//! the app trusts, every signature checked the way the updater and the 0.x copies check it. Throwaway keys only.

use crate::{
    assets::{Trusted, verify_asset},
    bridge::BridgeVerifier,
    package::{checks::write_checksum, signing::sign_release},
};
use bounty_board_clavren::keys::public_text;
use bounty_board_licence::b64encode;
use bounty_board_update::{
    names::{current_version, published_files, release_assets},
    signature::test_keys,
};
use ed25519_dalek::SigningKey;
use std::{collections::HashMap, fs, path::Path};

fn old_key(seed: u8) -> (String, String) {
    let key = SigningKey::from_bytes(&[seed; 32]);
    (b64encode(key.as_bytes()), public_text(&key.verifying_key()))
}

/// A folder of this version's assets, as the release build leaves it.
fn built() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for asset in release_assets(current_version()) {
        let path = folder.path().join(&asset);
        fs::write(&path, format!("MZ {asset}")).unwrap();
        write_checksum(&path).unwrap();
    }
    folder
}

fn environ(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    move |name| map.get(name).cloned()
}

/// Signs `dist` with `keys` (minisign hex, 0.x base64url), trusting the test keys.
fn sign_with(dist: &Path, minisign: &str, bridge: &str) -> Result<Vec<std::path::PathBuf>, String> {
    let (_, public) = test_keys();
    let verifier = BridgeVerifier::new(&[("test", &old_key(3).1)]).unwrap();
    let trusted = Trusted {
        release: &[public.as_str()],
        bridge: &verifier,
    };
    let env = environ(&[
        ("BOUNTY_BOARD_MINISIGN_KEY", minisign),
        ("BOUNTY_BOARD_SIGNING_KEY", bridge),
    ]);
    sign_release(dist, &env, &trusted)
}

fn signatures_in(dist: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dist)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with("sig"))
        .collect();
    names.sort();
    names
}

#[test]
fn test_a_signature_is_written_beside_its_checksum_and_verifies_with_the_pinned_keys() {
    let dist = built();
    let written = sign_with(dist.path(), &test_keys().0, &old_key(3).0).unwrap();
    assert_eq!(
        written.len(),
        6,
        "a .b3 and a signature for each of the three"
    );
    let mut published = published_files(current_version());
    published.sort();
    let mut present: Vec<String> = fs::read_dir(dist.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    present.sort();
    assert_eq!(present, published, "exactly what a release carries");
    let (_, public) = test_keys();
    let verifier = BridgeVerifier::new(&[("test", &old_key(3).1)]).unwrap();
    let trusted = Trusted {
        release: &[public.as_str()],
        bridge: &verifier,
    };
    for asset in release_assets(current_version()) {
        verify_asset(&dist.path().join(&asset), &trusted).unwrap();
    }
    let zip = release_assets(current_version()).pop().unwrap();
    assert!(
        fs::read(dist.path().join(format!("{zip}.sig")))
            .unwrap()
            .ends_with(b"\n")
    );
}

#[test]
fn unit_signing_without_the_key_signs_nothing() {
    for (minisign, bridge, missing) in [
        ("", "x", "BOUNTY_BOARD_MINISIGN_KEY"),
        ("  ", "x", "BOUNTY_BOARD_MINISIGN_KEY"),
        ("x", "", "BOUNTY_BOARD_SIGNING_KEY"),
        ("x", " \n", "BOUNTY_BOARD_SIGNING_KEY"),
    ] {
        let dist = built();
        let error = sign_with(dist.path(), minisign, bridge).unwrap_err();
        assert_eq!(
            error,
            format!(
                "{missing} is not set: the release can't be signed without its key; nothing was signed"
            )
        );
        assert!(signatures_in(dist.path()).is_empty());
    }
}

#[test]
fn unit_an_unreadable_key_signs_nothing_and_never_shows_the_key() {
    let short = b64encode(&[0; 31]);
    let long = format!("{}==", b64encode(&[0; 33]));
    for text in ["not a key", short.as_str(), long.as_str()] {
        let dist = built();
        let error = sign_with(dist.path(), &test_keys().0, text).unwrap_err();
        assert!(
            error.starts_with("BOUNTY_BOARD_SIGNING_KEY is not an Ed25519 private key"),
            "{error}"
        );
        assert!(!error.contains(text) && signatures_in(dist.path()).is_empty());
    }
    let dist = built();
    let error = sign_with(dist.path(), "zz", &old_key(3).0).unwrap_err();
    assert_eq!(
        error,
        "BOUNTY_BOARD_MINISIGN_KEY is not a release key (64 hex digits); nothing was signed"
    );
}

#[test]
fn test_the_key_is_read_from_its_raw_bytes() {
    let dist = built();
    let (secret, _) = old_key(3);
    sign_with(
        dist.path(),
        &format!("\n{}  ", test_keys().0),
        &format!("  {secret}\n"),
    )
    .unwrap();
    assert_eq!(signatures_in(dist.path()).len(), 3);
}

#[test]
fn test_a_key_the_app_does_not_trust_writes_no_signature() {
    let dist = built();
    let stranger = bounty_board_update::signature::encode(&[9; 32]);
    let error = sign_with(dist.path(), &stranger, &old_key(3).0).unwrap_err();
    assert_eq!(
        error,
        "BOUNTY_BOARD_MINISIGN_KEY is not the release key: its public half isn't one built into the app; nothing was signed"
    );
    assert!(signatures_in(dist.path()).is_empty());
}

#[test]
fn unit_signing_with_a_0x_key_the_app_doesnt_pin_signs_nothing() {
    let dist = built();
    let error = sign_with(dist.path(), &test_keys().0, &old_key(4).0).unwrap_err();
    assert_eq!(
        error,
        "BOUNTY_BOARD_SIGNING_KEY is not the release key: its public half isn't one built into the app; nothing was signed"
    );
    assert!(!error.contains(&old_key(4).0) && signatures_in(dist.path()).is_empty());
}

#[test]
fn unit_a_missing_asset_signs_nothing() {
    let dist = built();
    let setup = release_assets(current_version()).remove(1);
    fs::remove_file(dist.path().join(&setup)).unwrap();
    let error = sign_with(dist.path(), &test_keys().0, &old_key(3).0).unwrap_err();
    assert!(
        error.ends_with(&format!(
            "{setup} not found: build the release first; nothing was signed"
        )),
        "{error}"
    );
    assert!(signatures_in(dist.path()).is_empty());
}
