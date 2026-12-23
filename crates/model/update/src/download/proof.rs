/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:47.773559
+ Revised: 	2026/12/22 15:52:38.807809
*/

//! Proving a download: the signed checksum that vouches for it, and the check that the saved file matches that
//! checksum, the release key's signature and the shape of a Windows program.

use super::{LOG, MAX_SMALL_BYTES, ReleaseFiles};
use crate::{
    names::{TARGET, asset_name},
    ports::{UpdateError, UpdateProblem},
    release::Release,
    signature::{
        SignatureError,
        hashes::Hashes,
        minisign::{self, Accepted},
    },
};
use bounty_board_core::text::split_whitespace;
use std::io::Read;

/// What every Windows program starts with.
const PROGRAM_MARK: &[u8] = b"MZ";
const HEX_DIGITS: usize = 64;

/// A small file's bytes (a checksum or a signature), read only to [`MAX_SMALL_BYTES`] and a byte past it.
pub(super) fn read_small(files: &dyn ReleaseFiles, url: &str) -> Result<Vec<u8>, UpdateError> {
    let unreachable = |detail: String| UpdateError::new(UpdateProblem::Unreachable, detail);
    let body = files.open(url).map_err(|error| unreachable(error.0))?;
    let mut data = Vec::new();
    body.reader
        .take(MAX_SMALL_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|error| unreachable(format!("{}: {error}", files.shown(url))))?;
    Ok(data)
}

/// The BLAKE3 hash the `.b3` file at `url` holds, in lowercase: its first word, which must be 64 hex digits.
pub(super) fn expected_hash(files: &dyn ReleaseFiles, url: &str) -> Result<String, UpdateError> {
    let data = read_small(files, url)?;
    hash_in(&data).ok_or_else(|| {
        let detail = format!("{} holds no BLAKE3 hash", files.shown(url));
        UpdateError::new(UpdateProblem::Damaged, detail)
    })
}

/// The BLAKE3 hash a `.b3` file's bytes hold, in lowercase: its first word, which must be 64 hex digits, in a file
/// no longer than [`MAX_SMALL_BYTES`].
pub(super) fn hash_in(data: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(data);
    let digest = split_whitespace(&text)
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let hex = digest.chars().count() == HEX_DIGITS && digest.bytes().all(|b| b.is_ascii_hexdigit());
    (data.len() as u64 <= MAX_SMALL_BYTES && hex).then_some(digest)
}

/// The checksum a release publishes, with the signature that vouches for it (and its text, kept beside the
/// program for the check just before it is used).
pub(super) struct Vouched {
    pub(super) expected: String,
    pub(super) accepted: Accepted,
    pub(super) signature: String,
}

/// Refuses `release` unless its `.minisig` is a trusted key's signature of this version, this file and
/// `digest`; the build is not requested before.
pub(super) fn check_signature(
    files: &dyn ReleaseFiles,
    release: &Release,
    keys: &[String],
    digest: String,
) -> Result<Vouched, UpdateError> {
    let Some(url) = &release.signature_url else {
        return Err(refuse(release, "it has no .minisig file"));
    };
    let data = read_small(files, url)?;
    let comment = minisign::comment(
        &release.version,
        &asset_name(&release.version, TARGET),
        &digest,
    );
    let signature = String::from_utf8_lossy(&data).into_owned();
    minisign::accept(keys, &comment, &signature)
        .map(|accepted| Vouched {
            expected: digest,
            accepted,
            signature,
        })
        .map_err(|error| refuse(release, why(&error)))
}

/// The saved file must be the one the checksum names, the one the signature covers, and a program.
pub(super) fn verify(
    release: &Release,
    name: &str,
    vouched: &Vouched,
    actual: &Hashes,
) -> Result<(), UpdateError> {
    let expected = &vouched.expected;
    if actual.checksum != *expected {
        tracing::warn!(target: LOG, "{name} doesn't match its checksum: expected {expected}, got {}", actual.checksum);
        let detail = format!("checksum mismatch for {name}");
        return Err(UpdateError::new(UpdateProblem::Damaged, detail));
    }
    vouched
        .accepted
        .verify_file(&actual.prehash)
        .map_err(|_| refuse(release, "the download isn't the file its signature covers"))
}

/// Whether `head` (a file's first bytes) starts as a Windows program does.
pub(super) fn is_program(head: &[u8]) -> bool {
    head.starts_with(PROGRAM_MARK)
}

pub(super) fn why(error: &SignatureError) -> &'static str {
    match error {
        SignatureError::Parse(minisign::RELEASE_KEY) => "a trusted key can't be read",
        SignatureError::Parse(_) => "it isn't a minisign signature",
        SignatureError::Signature | SignatureError::Random(_) => {
            "it doesn't match the checksum under any trusted key"
        }
    }
}

fn refuse(release: &Release, why: &str) -> UpdateError {
    tracing::warn!(target: LOG, "refusing version {}: it isn't signed by Bounty Board ({why})", release.version);
    let detail = format!("version {}: {why}", release.version);
    UpdateError::new(UpdateProblem::Unsigned, detail)
}
