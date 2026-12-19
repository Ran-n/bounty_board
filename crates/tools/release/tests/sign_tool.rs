/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:56.195701
+ Revised: 	2026/12/15 20:49:56.195701
*/

//! `bounty-board-sign` and `bounty-board-asset-name` as the release steps run them: real processes, real files,
//! and the same checks the updater and the 0.x copies make. Only throwaway keys, in temporary folders.

use bounty_board_update::{
    names::{TARGET, asset_name, bridge_zip_name, current_version},
    signature::{RELEASE_KEYS, hashes::hashes_of, minisign, public_key},
};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn tool(name: &str, arguments: &[&str], input: Option<&str>) -> Output {
    let program = match name {
        "sign" => env!("CARGO_BIN_EXE_bounty-board-sign"),
        _ => env!("CARGO_BIN_EXE_bounty-board-asset-name"),
    };
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the tool starts");
    let mut stdin = child.stdin.take().expect("piped input");
    stdin
        .write_all(input.unwrap_or_default().as_bytes())
        .expect("write the input");
    drop(stdin);
    child.wait_with_output().expect("the tool finishes")
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}

/// The updater's own check of `asset`'s `.minisig` against `public`, for `bytes`.
fn updater_accepts(asset: &Path, public: &str, bytes: &[u8]) -> bool {
    let name = asset.file_name().unwrap().to_str().unwrap();
    let signature = fs::read_to_string(asset.with_file_name(format!("{name}.minisig"))).unwrap();
    let hashes = hashes_of(bytes);
    let comment = minisign::comment(current_version(), name, &hashes.checksum);
    minisign::accept(&[public], &comment, &signature)
        .and_then(|accepted| accepted.verify_file(&hashes.prehash))
        .is_ok()
}

#[test]
fn entry_point_a_generated_key_signs_an_asset_the_updater_and_minisign_accept() {
    let directory = tempfile::tempdir().unwrap();
    let secret = directory.path().join("release.key");
    let generated = tool("sign", &["keygen", text(&secret)], None);
    assert!(generated.status.success(), "{}", stderr(&generated));
    let printed = stdout(&generated);
    let (public, minisign_form) = printed.split_once('\n').expect("two lines");
    let (public, minisign_form) = (public.trim(), minisign_form.trim());
    assert_eq!(public.len(), 64, "a public key is 32 bytes of hex");
    assert_eq!(
        stdout(&tool("sign", &["public", text(&secret)], None)),
        printed
    );

    let name = asset_name(current_version(), TARGET);
    let asset = directory.path().join(&name);
    fs::write(&asset, b"MZ a release build").unwrap();
    let signed = tool("sign", &["sign", text(&secret), text(&asset)], None);
    assert!(signed.status.success(), "{}", stderr(&signed));
    assert!(updater_accepts(&asset, public, b"MZ a release build"));
    assert!(!updater_accepts(&asset, public, b"MZ other"));

    let key = minisign_verify::PublicKey::from_base64(minisign_form).unwrap();
    let signature =
        minisign_verify::Signature::from_file(asset.with_file_name(format!("{name}.minisig")))
            .unwrap();
    assert!(key.verify(b"MZ a release build", &signature, false).is_ok());

    // `verify` trusts only the keys the app is built with, never one made a moment ago.
    assert!(!RELEASE_KEYS.contains(&public));
    let verified = tool("sign", &["verify", text(&asset)], None);
    assert!(!verified.status.success());
    assert!(
        stderr(&verified).contains("isn't signed with Bounty Board's release key"),
        "{}",
        stderr(&verified)
    );
}

#[test]
fn entry_point_a_key_piped_in_signs_without_resting_in_a_file() {
    let directory = tempfile::tempdir().unwrap();
    let secret = format!("{}\n", "5a".repeat(32));
    let public = public_key(secret.trim()).unwrap();
    let shown = tool("sign", &["public", "-"], Some(&secret));
    assert!(shown.status.success(), "{}", stderr(&shown));
    assert!(stdout(&shown).starts_with(&public));

    let name = asset_name(current_version(), TARGET);
    let asset = directory.path().join(&name);
    fs::write(&asset, b"MZ a release build").unwrap();
    let signed = tool("sign", &["sign", "-", text(&asset)], Some(&secret));
    assert!(signed.status.success(), "{}", stderr(&signed));
    assert!(updater_accepts(&asset, &public, b"MZ a release build"));
    let mut files: Vec<String> = fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            name.clone(),
            format!("{name}.b3"),
            format!("{name}.minisig")
        ]
    );

    let empty = tool("sign", &["sign", "-", text(&asset)], Some(""));
    assert!(!empty.status.success());
    assert!(
        stderr(&empty).contains("the secret key"),
        "{}",
        stderr(&empty)
    );
}

#[test]
fn entry_point_the_bridge_zip_is_signed_with_the_0x_key_and_checked_against_the_pinned_one() {
    let directory = tempfile::tempdir().unwrap();
    let old_key = directory.path().join("0x.key");
    // A throwaway Ed25519 key in the 0.x key's text form (base64url of 32 bytes).
    fs::write(&old_key, "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc\n").unwrap();
    let name = bridge_zip_name(current_version());
    let zip = directory.path().join(&name);
    fs::write(&zip, b"PK a zip").unwrap();
    let signed = tool("sign", &["sign-bridge", text(&old_key), text(&zip)], None);
    assert!(signed.status.success(), "{}", stderr(&signed));
    assert_eq!(stdout(&signed).lines().count(), 2, "the .b3 and the .sig");
    let sig = fs::read_to_string(directory.path().join(format!("{name}.sig"))).unwrap();
    assert!(sig.ends_with('\n') && sig.trim().len() == 86, "{sig:?}");
    // The throwaway key isn't the 0.x copies' `r1`: `verify` refuses it.
    let verified = tool("sign", &["verify", text(&zip)], None);
    assert!(
        stderr(&verified).contains("isn't signed with the 0.x release key"),
        "{}",
        stderr(&verified)
    );
}

#[test]
fn entry_point_the_asset_name_tool_prints_this_versions_names() {
    let portable = tool("asset-name", &[TARGET], None);
    assert!(portable.status.success(), "{}", stderr(&portable));
    assert_eq!(stdout(&portable), asset_name(current_version(), TARGET));
    let bridge = tool("asset-name", &["--bridge"], None);
    assert_eq!(stdout(&bridge), bridge_zip_name(current_version()));
    let refused = tool("asset-name", &["plan9-mips"], None);
    assert!(!refused.status.success());
    assert!(
        stderr(&refused).starts_with("Unknown target plan9-mips"),
        "{}",
        stderr(&refused)
    );
}

#[test]
fn entry_point_an_unknown_command_prints_the_usage_and_fails() {
    let output = tool("sign", &["frobnicate"], None);
    assert!(!output.status.success());
    assert!(stderr(&output).starts_with("Usage:"), "{}", stderr(&output));
    assert_eq!(stdout(&output), "");
}
