/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:55.627339
+ Revised: 	2026/12/15 20:49:55.627339
*/

//! Signing each kind of asset with its own key and format, all or nothing, and checking what is beside one.

use crate::{
    assets::{Trusted, sign_asset, sign_bridge, verify_asset},
    bridge::BridgeVerifier,
    sign::verified,
};
use bounty_board_clavren::keys::public_text;
use bounty_board_licence::b64encode;
use bounty_board_update::{
    names::{TARGET, asset_name, bridge_zip_name, current_version, installer_name},
    signature::{hashes::hashes_of, minisign, test_keys},
};
use ed25519_dalek::SigningKey;
use std::{fs, path::PathBuf};

const BYTES: &[u8] = b"MZ a release build";

/// `name` written in a new folder with [`BYTES`]; the folder lives as long as the returned guard.
fn asset(name: &str) -> (tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(name);
    fs::write(&path, BYTES).unwrap();
    (folder, path)
}

fn portable() -> String {
    asset_name(current_version(), TARGET)
}

/// The old Ed25519 key, as the 0.x signing kept it (base64url), and the verifier trusting it.
fn bridge_key() -> (String, BridgeVerifier) {
    let key = SigningKey::from_bytes(&[5; 32]);
    let public = public_text(&key.verifying_key());
    (
        b64encode(key.as_bytes()),
        BridgeVerifier::new(&[("test", &public)]).unwrap(),
    )
}

fn names_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn unit_a_release_asset_gets_its_checksum_and_a_minisig_the_updater_accepts() {
    let (secret, public) = test_keys();
    for name in [portable(), installer_name(current_version(), TARGET)] {
        let (folder, path) = asset(&name);
        let written = sign_asset(&secret, &path).unwrap();
        assert_eq!(written.len(), 2);
        assert_eq!(
            names_in(folder.path()),
            [
                name.clone(),
                format!("{name}.b3"),
                format!("{name}.minisig")
            ]
        );
        let hashes = hashes_of(BYTES);
        let b3 = fs::read_to_string(folder.path().join(format!("{name}.b3"))).unwrap();
        assert_eq!(b3, format!("{}  {name}\n", hashes.checksum));
        let text = fs::read_to_string(folder.path().join(format!("{name}.minisig"))).unwrap();
        let comment = minisign::comment(current_version(), &name, &hashes.checksum);
        let accepted = minisign::accept(&[&public], &comment, &text).unwrap();
        assert!(accepted.verify_file(&hashes.prehash).is_ok());
        let bridge = BridgeVerifier::new(&[]).unwrap();
        let trusted = Trusted {
            release: &[&public],
            bridge: &bridge,
        };
        assert_eq!(verify_asset(&path, &trusted), Ok(()));
    }
}

#[test]
fn unit_the_bridge_zip_gets_the_sig_a_0x_copy_accepts() {
    let (secret, verifier) = bridge_key();
    let name = bridge_zip_name(current_version());
    let (folder, path) = asset(&name);
    sign_bridge(&secret, &path).unwrap();
    assert_eq!(
        names_in(folder.path()),
        [name.clone(), format!("{name}.b3"), format!("{name}.sig")]
    );
    let sig = fs::read(folder.path().join(format!("{name}.sig"))).unwrap();
    assert_eq!(verifier.check(&hashes_of(BYTES).checksum, &sig), Ok(()));
    let trusted = Trusted {
        release: &[],
        bridge: &verifier,
    };
    assert_eq!(verify_asset(&path, &trusted), Ok(()));
    // The 0.x copies' own key never signed it.
    let pinned = BridgeVerifier::pinned();
    let error = verify_asset(
        &path,
        &Trusted {
            release: &[],
            bridge: &pinned,
        },
    )
    .unwrap_err();
    assert!(
        error.contains("isn't signed with the 0.x release key"),
        "{error}"
    );
}

#[test]
fn unit_each_asset_takes_only_its_own_kind_of_signature() {
    let (secret, _) = test_keys();
    let (bridge_secret, _) = bridge_key();
    let (_zip_folder, zip) = asset(&bridge_zip_name(current_version()));
    let error = sign_asset(&secret, &zip).unwrap_err();
    assert!(error.contains("sign-bridge"), "{error}");
    let (_folder, exe) = asset(&portable());
    let error = sign_bridge(&bridge_secret, &exe).unwrap_err();
    assert!(error.contains("isn't the 0.x bridge zip"), "{error}");
}

#[test]
fn unit_only_this_versions_assets_are_signed() {
    let (secret, _) = test_keys();
    for name in [
        asset_name("0.0.1", TARGET),
        format!("{}.b3", portable()),
        format!("{}-rc.1", portable()),
    ] {
        let (folder, path) = asset(&name);
        let error = sign_asset(&secret, &path).unwrap_err();
        assert!(
            error.contains("isn't an asset of Bounty Board"),
            "{name}: {error}"
        );
        assert_eq!(names_in(folder.path()), [name]);
    }
}

#[test]
fn unit_a_missing_asset_or_a_bad_key_signs_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join(portable());
    let error = sign_asset(&test_keys().0, &missing).unwrap_err();
    assert!(error.contains("couldn't be read"), "{error}");
    let (folder, path) = asset(&portable());
    let error = sign_asset("not hex", &path).unwrap_err();
    assert_eq!(
        error,
        "the secret key isn't 64 hex digits; nothing was signed"
    );
    let (zip_folder, zip) = asset(&bridge_zip_name(current_version()));
    let error = sign_bridge("not a key", &zip).unwrap_err();
    assert!(
        error.ends_with("nothing was signed") && !error.contains("not a key"),
        "{error}"
    );
    assert_eq!(names_in(folder.path()).len(), 1);
    assert_eq!(names_in(zip_folder.path()).len(), 1);
}

#[test]
fn unit_a_changed_asset_or_checksum_fails_the_check() {
    let (secret, public) = test_keys();
    let bridge = BridgeVerifier::new(&[]).unwrap();
    let trusted = Trusted {
        release: &[&public],
        bridge: &bridge,
    };
    let (folder, path) = asset(&portable());
    sign_asset(&secret, &path).unwrap();
    fs::write(&path, b"MZ changed").unwrap();
    let error = verify_asset(&path, &trusted).unwrap_err();
    assert!(error.contains("doesn't match it"), "{error}");
    let b3 = folder.path().join(format!("{}.b3", portable()));
    fs::write(
        &b3,
        format!("{}  {}\n", hashes_of(b"MZ changed").checksum, portable()),
    )
    .unwrap();
    let error = verify_asset(&path, &trusted).unwrap_err();
    assert!(
        error.contains("isn't signed with Bounty Board's release key"),
        "{error}"
    );
    fs::remove_file(&b3).unwrap();
    assert!(
        verify_asset(&path, &trusted)
            .unwrap_err()
            .contains("couldn't be read")
    );
}

#[test]
fn unit_verify_names_every_asset_it_checked_and_stops_at_the_first_refusal() {
    let (secret, public) = test_keys();
    let bridge = BridgeVerifier::new(&[]).unwrap();
    let trusted = Trusted {
        release: &[&public],
        bridge: &bridge,
    };
    let (_folder, path) = asset(&portable());
    sign_asset(&secret, &path).unwrap();
    let shown = path.to_str().unwrap();
    let answer = verified(&[shown, shown], &trusted).unwrap();
    assert_eq!(answer.lines().count(), 2);
    assert!(
        answer.starts_with(shown)
            && answer.contains("signed with one of Bounty Board's release keys")
    );
    let untrusted = Trusted {
        release: &[],
        bridge: &bridge,
    };
    assert!(verified(&[shown], &untrusted).is_err());
}

#[test]
fn unit_a_path_without_a_file_name_signs_nothing() {
    let error = sign_asset(&test_keys().0, std::path::Path::new("..")).unwrap_err();
    assert!(error.contains("has no usable file name"), "{error}");
}
