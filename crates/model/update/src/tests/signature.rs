/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:50.085156
+ Revised: 	2026/12/15 20:49:50.085156
*/

//! The minisign format: what the updater accepts, and that the real format is written (the in-app updater
//! standard's signature tests, from Orin's `orin-update`).

use crate::{
    signature::{
        RELEASE_KEYS, SECRET_KEY, SignatureError, encode, generate,
        hashes::hashes_of,
        minisign::{accept, comment, public_key, sign},
        public_key as public_hex, sign_release, test_keys,
    },
    version::Version,
};
use base64::{Engine, engine::general_purpose::STANDARD};

pub(super) const FILE: &[u8] = b"a release binary";
pub(super) const ASSET: &str = "bounty-board-1.4.0-windows-x86_64-portable.exe";

pub(super) fn v(text: &str) -> Version {
    crate::version::parse_version(text).unwrap()
}

/// The `.minisig` text `secret` makes for [`FILE`] published as [`ASSET`], version 1.4.0.
pub(super) fn signed(secret: &str) -> String {
    signed_as(secret, "1.4.0")
}

/// [`FILE`] published as [`ASSET`], signed as `version`.
pub(super) fn signed_as(secret: &str, version: &str) -> String {
    sign_release(secret, v(version), ASSET, &hashes_of(FILE)).unwrap()
}

/// The trusted comment the updater expects for [`FILE`] published as [`ASSET`], version 1.4.0.
pub(super) fn expected() -> String {
    comment(v("1.4.0"), ASSET, &hashes_of(FILE).checksum)
}

/// The four lines of a `.minisig` text.
pub(super) fn lines(text: &str) -> [String; 4] {
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    lines.try_into().expect("a .minisig has four lines")
}

#[test]
fn unit_a_signature_is_accepted_only_for_its_own_comment_file_and_key() {
    let (secret, public) = test_keys();
    let text = signed(&secret);
    let accepted = accept(&[&public], &expected(), &text).unwrap();
    assert_eq!(accepted.verify_file(&hashes_of(FILE).prehash), Ok(()));
    let checksum = hashes_of(FILE).checksum;
    for other in [
        comment(v("1.3.0"), ASSET, &checksum),
        comment(
            v("1.4.0"),
            "bounty-board-1.4.0-windows-x86_64-setup.exe",
            &checksum,
        ),
        comment(v("1.4.0"), ASSET, &hashes_of(b"other bytes").checksum),
    ] {
        assert_eq!(
            accept(&[&public], &other, &text),
            Err(SignatureError::Signature)
        );
    }
    assert_eq!(
        accepted.verify_file(&hashes_of(b"other bytes").prehash),
        Err(SignatureError::Signature)
    );
    let stranger = public_hex(&encode(&[8_u8; 32])).unwrap();
    assert_eq!(
        accept(&[&stranger], &expected(), &text),
        Err(SignatureError::Signature)
    );
}

#[test]
fn unit_the_comment_is_one_line_and_ignores_the_case_of_the_hash() {
    let checksum = hashes_of(FILE).checksum;
    let lower = comment(v("1.4.0"), ASSET, &checksum);
    assert_eq!(lower, comment(v("1.4.0"), ASSET, &checksum.to_uppercase()));
    assert_eq!(
        lower,
        format!("bounty-board-release-v2 version:1.4.0 file:{ASSET} blake3:{checksum}")
    );
    let (secret, _) = test_keys();
    let prehash = hashes_of(FILE).prehash;
    for split in ["two\nlines", "two\rlines"] {
        assert_eq!(
            sign(&secret, split, &prehash),
            Err(SignatureError::Parse("the trusted comment"))
        );
    }
}

#[test]
fn unit_text_that_is_not_a_prehashed_minisign_signature_is_named() {
    let (secret, public) = test_keys();
    let text = signed(&secret);
    let [untrusted, first, trusted, global] = lines(&text);
    // minisign's older mode signs the file itself; the app never writes or reads it.
    let mut legacy = STANDARD.decode(&first).unwrap();
    legacy[..2].copy_from_slice(b"Ed");
    let legacy = STANDARD.encode(legacy);
    for bad in [
        String::new(),
        "not a signature\n".to_owned(),
        // The 0.x format (base64url of an Ed25519 signature) is not accepted by the updater.
        format!("{}\n", "A".repeat(86)),
        format!("{untrusted}\n{first}\n{trusted}\n"),
        format!("{first}\n{trusted}\n{global}\n"),
        format!("{untrusted}\n{first}\n{}\n{global}\n", &trusted[9..]),
        format!("{untrusted}\n{legacy}\n{trusted}\n{global}\n"),
        format!("{untrusted}\n{}\n{trusted}\n{global}\n", &first[..96]),
        format!("{untrusted}\n{first}\n{trusted}\n{}\n", &global[..84]),
        format!("{untrusted}\n{first}\n{trusted}\nnot base64!\n"),
    ] {
        assert_eq!(
            accept(&[&public], &expected(), &bad),
            Err(SignatureError::Parse("the signature")),
            "{bad:?}"
        );
    }
    assert_eq!(
        accept(&["abc"], &expected(), &text),
        Err(SignatureError::Parse("the release key"))
    );
    assert_eq!(
        public_key("abc"),
        Err(SignatureError::Parse("the release key"))
    );
}

#[test]
fn unit_generated_keys_differ_and_sign() {
    let first = generate().unwrap();
    let second = generate().unwrap();
    assert_ne!(first, second);
    let hashes = hashes_of(b"a build");
    let text = sign_release(&first, v("1.0.0"), "bounty-board", &hashes).unwrap();
    let comment = comment(v("1.0.0"), "bounty-board", &hashes.checksum);
    let accepted = accept(&[public_hex(&first).unwrap()], &comment, &text).unwrap();
    assert_eq!(accepted.verify_file(&hashes.prehash), Ok(()));
}

#[test]
fn unit_malformed_secret_keys_are_named() {
    let hashes = hashes_of(b"a build");
    assert_eq!(
        sign_release("abc", v("1.0.0"), "bounty-board", &hashes),
        Err(SignatureError::Parse(SECRET_KEY))
    );
    assert_eq!(public_hex("zz"), Err(SignatureError::Parse(SECRET_KEY)));
    assert_eq!(
        public_hex(&"é".repeat(32)),
        Err(SignatureError::Parse(SECRET_KEY))
    );
}

#[test]
fn unit_the_embedded_release_keys_are_valid_and_distinct() {
    for key in RELEASE_KEYS {
        assert!(public_key(key).is_ok(), "{key} is a public key");
    }
    let mut keys = RELEASE_KEYS.to_vec();
    keys.dedup();
    assert_eq!(keys.len(), RELEASE_KEYS.len(), "the backup is its own key");
}

#[test]
fn unit_both_hashes_match_their_reference_values() {
    // BLAKE3 and BLAKE2b-512 of the empty input, from each algorithm's own test vectors.
    let empty = hashes_of(b"");
    assert_eq!(
        empty.checksum,
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );
    assert_eq!(
        encode(&empty.prehash),
        "786a02f742015903c6c6fd852552d272912f4740e15847618a86e217f71f5419\
         d25e1031afee585313896444934eb04b903a685b1448b755d56f701afe9be2ce"
    );
}

#[test]
fn unit_hashing_in_pieces_equals_hashing_at_once() {
    let bytes: Vec<u8> = (0..=255).cycle().take(200_000).collect();
    let mut hasher = crate::signature::hashes::FileHasher::default();
    std::io::copy(&mut bytes.as_slice(), &mut hasher).unwrap();
    assert_eq!(hasher.finish(), hashes_of(&bytes));
    assert_ne!(hashes_of(&bytes), hashes_of(&bytes[1..]));
}
