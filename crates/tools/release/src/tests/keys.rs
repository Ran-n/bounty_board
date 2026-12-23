/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:56.018972
+ Revised: 	2026/12/20 15:33:07.360755
*/

//! The release keys: made only where no file is, read without the white space around them, from a file, a pipe
//! or a hidden prompt, and every failure named for someone at a terminal.

use crate::{
    keys::{keygen, keys, keys_in, prompt_hidden, public, read_piped, read_secret, write_new},
    reason,
    sign::{USAGE, run},
};
use bounty_board_update::signature::{
    RELEASE_KEYS, SECRET_KEY, SignatureError, minisign, public_key, test_keys,
};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

/// A standard input that fails at once, as a closed or broken pipe does.
struct BrokenInput;

impl Read for BrokenInput {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("the pipe broke"))
    }
}

#[test]
fn unit_a_malformed_secret_key_is_reported_in_words_for_a_terminal() {
    assert_eq!(
        reason(SignatureError::Parse(SECRET_KEY)),
        "the secret key isn't 64 hex digits"
    );
    assert_eq!(
        reason(SignatureError::Signature),
        SignatureError::Signature.to_string()
    );
}

#[test]
fn unit_an_unknown_command_prints_the_usage() {
    for arguments in [
        &["sign"][..],
        &["verify"],
        &["sign-bridge", "key"],
        &[],
        &["nonsense"],
    ] {
        assert_eq!(run(arguments), Err(USAGE.to_owned()), "{arguments:?}");
    }
}

#[test]
fn regression_a_key_that_cannot_be_written_leaves_no_file_behind() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("release.key");
    let refusal = write_new(&path, |file| {
        file.write_all(b"half a k")?;
        Err(io::Error::other("the disk is full"))
    })
    .unwrap_err();
    assert!(refusal.contains("the disk is full"), "{refusal}");
    assert!(!path.exists(), "the next keygen isn't refused");
    assert_eq!(write_new(&path, |file| file.write_all(b"key")), Ok(()));
}

#[cfg(windows)]
#[test]
fn unit_an_unfinished_key_that_wont_go_is_named_in_the_refusal() {
    use std::os::windows::fs::OpenOptionsExt;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("release.key");
    let mut holder = None;
    let refusal = write_new(&path, |_| {
        // Held open by another handle that shares reading and writing, never deleting.
        holder = Some(
            fs::OpenOptions::new()
                .read(true)
                .share_mode(1 | 2)
                .open(&path)?,
        );
        Err(io::Error::other("the disk is full"))
    })
    .unwrap_err();
    assert!(
        refusal.contains(
            "couldn't be written: the disk is full, and the unfinished file couldn't be removed: "
        ),
        "{refusal}"
    );
    drop(holder);
    fs::remove_file(&path).unwrap();
}

#[test]
fn unit_keygen_never_writes_over_a_key() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("release.key");
    let printed = keygen(&path).unwrap();
    let secret = fs::read_to_string(&path).unwrap();
    assert_eq!(printed, public(secret.trim()).unwrap());
    let refusal = keygen(&path).unwrap_err();
    assert!(refusal.contains("couldn't be created"), "{refusal}");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        secret,
        "the first key is kept"
    );
}

#[test]
fn unit_the_public_half_is_printed_in_hex_and_in_minisigns_form() {
    let (secret, public_hex) = test_keys();
    let printed = public(&secret).unwrap();
    assert_eq!(
        printed,
        format!(
            "{public_hex}\n{}",
            minisign::public_key(&public_hex).unwrap()
        )
    );
    assert_eq!(public_key(&secret).unwrap(), public_hex);
    assert_eq!(
        public("not hex"),
        Err("the secret key isn't 64 hex digits".to_owned())
    );
}

#[test]
fn unit_the_built_in_keys_are_printed_or_their_absence_named() {
    let (_, public_hex) = test_keys();
    assert_eq!(
        keys_in(&[&public_hex]),
        Ok(minisign::public_key(&public_hex).unwrap())
    );
    assert!(keys_in(&["not a key"]).is_err());
    assert!(keys_in(&[]).is_err_and(|why| why.contains("keygen")));
    assert_eq!(RELEASE_KEYS.len(), 2, "the signing key and its backup");
    assert_eq!(keys().unwrap().lines().count(), RELEASE_KEYS.len());
}

/// Whoever checks a download by hand takes the key from the README: it must be the one the app trusts.
#[test]
fn contract_the_readme_publishes_the_built_in_keys() {
    let readme = include_str!("../../../../../README.md");
    for key in keys().unwrap().lines() {
        assert!(readme.contains(key), "{key} is not in the README");
    }
}

#[test]
fn unit_a_key_file_is_read_without_its_surrounding_whitespace() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("release.key");
    fs::write(&path, "  5a5a \n").unwrap();
    assert_eq!(read_secret(&path), Ok("5a5a".to_owned()));
}

#[test]
fn unit_a_missing_key_file_names_the_file_it_could_not_read() {
    let refusal = read_secret(Path::new("no-such-folder/release.key")).unwrap_err();
    assert!(
        refusal.starts_with("no-such-folder") && refusal.contains("couldn't be read"),
        "{refusal}"
    );
}

#[test]
fn unit_piped_input_is_read_to_its_end() {
    assert_eq!(read_piped(&b"abc\ndef"[..]), Ok("abc\ndef".to_owned()));
}

#[test]
fn unit_piped_input_that_breaks_is_refused_with_the_reason() {
    let refusal = read_piped(BrokenInput).unwrap_err();
    assert!(
        refusal.contains("standard input") && refusal.contains("the pipe broke"),
        "{refusal}"
    );
}

#[test]
fn unit_a_prompt_that_fails_is_refused_with_the_reason() {
    let refusal = prompt_hidden(|_| Err(io::Error::other("no console"))).unwrap_err();
    assert!(
        refusal.contains("from the terminal") && refusal.contains("no console"),
        "{refusal}"
    );
}

#[test]
fn unit_the_prompt_is_asked_once_and_its_answer_returned() {
    let mut asked = Vec::new();
    let answer = prompt_hidden(|message| {
        asked.push(message.to_owned());
        Ok("secret".to_owned())
    });
    assert_eq!(answer, Ok("secret".to_owned()));
    assert_eq!(asked.len(), 1);
    assert!(asked[0].contains("isn't shown"), "{}", asked[0]);
}
