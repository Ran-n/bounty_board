/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:55.829361
+ Revised: 	2026/12/16 00:08:21.864610
*/

//! The 0.x copies' `.sig` (`tests/adapters/test_release_signing.py`): an Ed25519 signature of the digest in the
//! `.b3`. The verifier accepts it only under a key it trusts, and refuses a missing, malformed, oversized,
//! foreign or tampered one; `signature_file` writes what the verifier reads. The key helpers
//! (`platform/clavren`'s `keys`) read and refuse keys the same way for the licence server.

use crate::bridge::{BRIDGE_KEYS, BridgeVerifier, signature_file};
use bounty_board_clavren::keys::{private_key, public_keys, public_text};
use bounty_board_licence::{b64decode, b64encode};
use ed25519_dalek::{Signature, SigningKey, Verifier};

fn key() -> SigningKey {
    SigningKey::from_bytes(&[3; 32])
}

fn other() -> SigningKey {
    SigningKey::from_bytes(&[4; 32])
}

fn digest() -> String {
    blake3::hash(b"a release").to_hex().to_string()
}

/// The `.sig` bytes the release tool writes for `digest`.
fn sig(key: &SigningKey, digest: &str) -> Vec<u8> {
    signature_file(key, digest).into_bytes()
}

fn verifier() -> BridgeVerifier {
    let public = public_text(&key().verifying_key());
    BridgeVerifier::new(&[("test", &public)]).unwrap()
}

#[test]
fn test_the_pinned_release_key_is_a_valid_public_key() {
    assert_eq!(BRIDGE_KEYS.map(|(id, _)| id), ["r1"]);
    assert_eq!(public_keys(&BRIDGE_KEYS).unwrap().len(), 1);
    assert_eq!(
        BRIDGE_KEYS[0].1,
        "4hd_tVJxL6goNr6wvoLAJGRJ6xuvk46b6Q7t3erMR2s"
    );
    let signed = sig(&key(), &digest());
    assert!(
        BridgeVerifier::pinned().check(&digest(), &signed).is_err(),
        "only the 0.x key's signatures pass"
    );
}

#[test]
fn test_the_sig_file_is_the_signature_in_unpadded_base64url_and_a_newline() {
    let text = signature_file(&key(), &digest());
    assert!(
        text.ends_with('\n') && text.len() == 87 && !text.contains('='),
        "{text:?}"
    );
    let bytes: [u8; 64] = b64decode(text.trim()).unwrap().try_into().unwrap();
    assert!(
        key()
            .verifying_key()
            .verify(digest().as_bytes(), &Signature::from_bytes(&bytes))
            .is_ok()
    );
}

#[test]
fn test_a_signature_of_the_digest_by_a_trusted_key_is_accepted() {
    assert_eq!(verifier().check(&digest(), &sig(&key(), &digest())), Ok(()));
}

#[test]
fn test_surrounding_whitespace_around_the_signature_is_fine() {
    let mut padded = b"  ".to_vec();
    padded.extend_from_slice(signature_file(&key(), &digest()).trim().as_bytes());
    padded.extend_from_slice(b"\r\n");
    assert_eq!(verifier().check(&digest(), &padded), Ok(()));
}

#[test]
fn regression_every_white_space_python_strips_is_fine_vertical_tab_and_form_feed_too() {
    let mut padded = b"\x0b\x0c\t ".to_vec();
    padded.extend_from_slice(signature_file(&key(), &digest()).trim().as_bytes());
    padded.extend_from_slice(b"\x0b\x0c\r\n");
    assert_eq!(verifier().check(&digest(), &padded), Ok(()));
    let only_space = b"\x0b\x0c \t\r\n".to_vec();
    assert!(verifier().check(&digest(), &only_space).is_err());
}

#[test]
fn test_a_signature_by_a_key_nobody_trusts_is_refused() {
    let error = verifier()
        .check(&digest(), &sig(&other(), &digest()))
        .unwrap_err();
    assert!(
        error.to_string().contains("under any trusted key"),
        "{error}"
    );
}

#[test]
fn test_a_signature_of_another_digest_is_refused() {
    let tampered = blake3::hash(b"tampered").to_hex().to_string();
    let error = verifier()
        .check(&digest(), &sig(&key(), &tampered))
        .unwrap_err();
    assert!(
        error.to_string().contains("under any trusted key"),
        "{error}"
    );
}

#[test]
fn test_a_signature_is_accepted_under_any_one_of_several_trusted_keys() {
    let (old, new) = (
        public_text(&other().verifying_key()),
        public_text(&key().verifying_key()),
    );
    let verifier = BridgeVerifier::new(&[("old", &old), ("new", &new)]).unwrap();
    assert_eq!(verifier.check(&digest(), &sig(&key(), &digest())), Ok(()));
}

#[test]
fn test_no_trusted_key_at_all_refuses_everything() {
    assert!(
        BridgeVerifier::new(&[])
            .unwrap()
            .check(&digest(), &sig(&key(), &digest()))
            .is_err()
    );
}

#[test]
fn test_a_malformed_or_oversized_sig_is_refused_before_any_key_is_tried() {
    let good = sig(&key(), &digest());
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("newline only", b"\n".to_vec()),
        ("text", b"not a signature".to_vec()),
        ("one short", [vec![b'A'; 85], b"\n".to_vec()].concat()),
        ("one long", vec![b'A'; 87]),
        ("bad character", [vec![b'A'; 85], b"!".to_vec()].concat()),
        ("not ascii", vec![0xff; 86]),
        ("padding", vec![b'='; 86]),
        ("cut short", good[..good.len() - 2].to_vec()),
        ("oversized", good.repeat(50)),
    ];
    for (case, data) in cases {
        let error = verifier().check(&digest(), &data).unwrap_err();
        assert!(
            error.to_string().contains("isn't an Ed25519 signature"),
            "{case}: {error}"
        );
    }
}

#[test]
fn test_a_trusted_key_that_isnt_a_key_is_refused_at_construction() {
    let error = BridgeVerifier::new(&[("r1", "short")]).unwrap_err();
    assert!(error.to_string().contains("trusted key r1"), "{error}");
}

#[test]
fn test_ed25519_signatures_are_deterministic_and_depend_on_the_key() {
    assert_eq!(
        signature_file(&key(), &digest()),
        signature_file(&key(), &digest())
    );
    assert_ne!(
        signature_file(&key(), &digest()),
        signature_file(&other(), &digest())
    );
}

#[test]
fn test_a_private_key_text_reads_back_to_the_same_key() {
    let restored = private_key(&b64encode(key().as_bytes())).unwrap();
    assert_eq!(
        public_text(&restored.verifying_key()),
        public_text(&key().verifying_key())
    );
}

#[test]
fn test_a_private_key_text_that_isnt_one_is_refused_without_echoing_it() {
    let texts = [
        String::new(),
        "short".to_owned(),
        b64encode(&[0; 31]),
        b64encode(&[0; 33]),
        format!("{}=", "A".repeat(44)),
    ];
    for text in texts {
        let error = private_key(&text).unwrap_err();
        assert_eq!(
            error.to_string(),
            "not a 32-byte base64url Ed25519 private key",
            "{text:?}"
        );
    }
}
