/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:50.394193
+ Revised: 	2026/12/15 20:49:50.394193
*/

//! What the updater writes is real minisign, a changed file is refused where it changed, and a proven comment
//! never stands in for the file's own proof.

use super::signature::{ASSET, FILE, expected, lines, signed, signed_as};
use crate::{
    signature::{
        SignatureError, encode,
        hashes::hashes_of,
        minisign::{accept, comment, public_key, sign},
        public_key as public_hex, sign_release, test_keys,
    },
    version::Version,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use proptest::prelude::*;

#[test]
fn contract_an_independent_minisign_verifier_accepts_what_the_app_signs() {
    let (secret, public) = test_keys();
    let text = signed(&secret);
    let key = minisign_verify::PublicKey::from_base64(&public_key(&public).unwrap())
        .expect("the public key is in minisign's format");
    let signature = minisign_verify::Signature::decode(&text).expect("a minisign signature");
    assert_eq!(signature.trusted_comment(), expected());
    assert!(key.verify(FILE, &signature, false).is_ok());
    assert!(key.verify(b"other bytes", &signature, false).is_err());
    let older = minisign_verify::Signature::decode(&signed_as(&secret, "1.3.0")).unwrap();
    assert!(key.verify(FILE, &older, false).is_ok());
    assert_ne!(older.trusted_comment(), expected());
    let stranger = public_key(&public_hex(&encode(&[8_u8; 32])).unwrap()).unwrap();
    let stranger = minisign_verify::PublicKey::from_base64(&stranger).unwrap();
    assert!(stranger.verify(FILE, &signature, false).is_err());
}

#[test]
fn unit_a_key_always_has_the_same_minisign_form() {
    let (secret, public) = test_keys();
    let form = public_key(&public).unwrap();
    assert_eq!(form.len(), 56, "42 bytes of base64");
    assert!(
        form.starts_with("RW"),
        "minisign keys start with RW: {form}"
    );
    assert_eq!(form, public_key(&public.to_uppercase()).unwrap());
    assert_eq!(signed(&secret), signed(&secret), "signing is deterministic");
}

#[test]
fn unit_a_changed_file_is_refused_at_the_part_that_changed() {
    let (secret, public) = test_keys();
    let text = signed(&secret);
    let [untrusted, first, trusted, global] = lines(&text);
    let relabelled = format!("untrusted comment: anything\n{first}\n{trusted}\n{global}\n");
    assert!(
        accept(&[&public], &expected(), &relabelled).is_ok(),
        "the untrusted comment isn't signed"
    );
    assert!(
        accept(&[&public], &expected(), &text.replace('\n', "\r\n")).is_ok(),
        "Windows line breaks"
    );
    let other_bytes = sign(&secret, &expected(), &hashes_of(b"other bytes").prehash).unwrap();
    let [_, other_first, _, _] = lines(&other_bytes);
    let [_, _, _, other_global] = lines(&signed_as(&secret, "1.3.0"));
    for forged in [
        format!("{untrusted}\n{other_first}\n{trusted}\n{global}\n"),
        format!("{untrusted}\n{first}\n{trusted}\n{other_global}\n"),
    ] {
        assert_eq!(
            accept(&[&public], &expected(), &forged),
            Err(SignatureError::Signature)
        );
    }
    let mut bytes = STANDARD.decode(&first).unwrap();
    bytes[2] ^= 1;
    let renumbered = format!(
        "{untrusted}\n{}\n{trusted}\n{global}\n",
        STANDARD.encode(bytes)
    );
    assert_eq!(
        accept(&[&public], &expected(), &renumbered),
        Err(SignatureError::Signature)
    );
}

#[test]
fn unit_a_proven_comment_over_a_first_signature_for_other_bytes_fails_the_file_check() {
    let (secret, public) = test_keys();
    let text = sign(&secret, &expected(), &hashes_of(b"other bytes").prehash).unwrap();
    let accepted = accept(&[&public], &expected(), &text).unwrap();
    assert_eq!(
        accepted.verify_file(&hashes_of(FILE).prehash),
        Err(SignatureError::Signature)
    );
}

#[test]
fn unit_either_trusted_key_is_enough_and_no_key_trusts_nothing() {
    let (primary, primary_public) = test_keys();
    let backup = encode(&[9_u8; 32]);
    let backup_public = public_hex(&backup).unwrap();
    let trusted = [primary_public.clone(), backup_public.clone()];
    for secret in [&primary, &backup] {
        assert!(accept(&trusted, &expected(), &signed(secret)).is_ok());
    }
    let old = signed(&primary);
    assert_eq!(
        accept(&[backup_public], &expected(), &old),
        Err(SignatureError::Signature)
    );
    let none: [&str; 0] = [];
    assert_eq!(
        accept(&none, &expected(), &old),
        Err(SignatureError::Signature)
    );
    for mixed in [
        ["abc".to_owned(), primary_public.clone()],
        [primary_public.clone(), "abc".to_owned()],
    ] {
        assert!(accept(&mixed, &expected(), &old).is_ok());
        let stranger = signed(&encode(&[3_u8; 32]));
        assert_eq!(
            accept(&mixed, &expected(), &stranger),
            Err(SignatureError::Signature)
        );
    }
    assert_eq!(
        ASSET,
        crate::names::asset_name("1.4.0", crate::names::TARGET)
    );
}

proptest! {
    /// Whatever is signed is accepted, and changing any one part of it is not.
    #[test]
    fn property_only_the_signed_release_is_accepted(
        seed in proptest::array::uniform32(proptest::num::u8::ANY),
        (major, minor, patch) in (0_u64..50, 0_u64..50, 0_u64..50),
        asset in "[a-z0-9._-]{1,40}",
        file in proptest::collection::vec(proptest::num::u8::ANY, 0..200),
        other in proptest::collection::vec(proptest::num::u8::ANY, 0..200),
    ) {
        let secret = encode(&seed);
        let keys = [public_hex(&secret).unwrap()];
        let version = Version::new(major, minor, patch);
        let hashes = hashes_of(&file);
        let text = sign_release(&secret, &version, &asset, &hashes).unwrap();
        let signed = comment(&version, &asset, &hashes.checksum);
        let accepted = accept(&keys, &signed, &text);
        prop_assert!(accepted.is_ok());
        prop_assert_eq!(accepted.unwrap().verify_file(&hashes.prehash), Ok(()));
        let newer = Version::new(major, minor, patch + 1);
        let renamed = format!("{asset}x");
        for changed in [comment(newer, &asset, &hashes.checksum), comment(&version, &renamed, &hashes.checksum)] {
            prop_assert_eq!(accept(&keys, &changed, &text), Err(SignatureError::Signature));
        }
        if other != file {
            let changed = comment(&version, &asset, &hashes_of(&other).checksum);
            prop_assert_eq!(accept(&keys, &changed, &text), Err(SignatureError::Signature));
            let accepted = accept(&keys, &signed, &text).unwrap();
            prop_assert_eq!(accepted.verify_file(&hashes_of(&other).prehash), Err(SignatureError::Signature));
        }
    }
}
