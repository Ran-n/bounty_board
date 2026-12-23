/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:51:58.859910
+ Revised: 	2026/12/23 17:22:59.700557
*/

//! The proof kept beside a prepared program, and the check against it just before the program is offered again
//! at a later start or put in place: anything may have written to the updates folder since the download (a disk
//! error, another program), so a prepared program is never trusted for being there.

use super::{
    CHUNK, LOG, MAX_SMALL_BYTES,
    proof::{Vouched, hash_in, is_program, why},
};
use crate::{
    names::{Build, TARGET},
    ports::{UpdateError, UpdateProblem},
    signature::{hashes::FileHasher, minisign},
    version::version_or_none,
};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

/// What the `.b3` line kept beside a prepared program is named after it: `bounty-board.exe.b3`.
pub const CHECKSUM_KEPT: &str = ".b3";
/// What the `.minisig` kept beside a prepared program is named after it: `bounty-board.exe.minisig`.
pub const SIGNATURE_KEPT: &str = ".minisig";

/// `program` with `suffix` added to its name.
fn beside(program: &Path, suffix: &str) -> PathBuf {
    let mut name = program.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    program.with_file_name(name)
}

fn error(problem: UpdateProblem, detail: String) -> UpdateError {
    UpdateError::new(problem, detail)
}

/// Writes the release's `.b3` line and `.minisig` beside where `program` is about to be kept.
pub(super) fn keep_proof(program: &Path, name: &str, vouched: &Vouched) -> Result<(), UpdateError> {
    let line = format!("{}  {name}\n", vouched.expected);
    for (path, text) in [
        (beside(program, CHECKSUM_KEPT), line.as_str()),
        (beside(program, SIGNATURE_KEPT), vouched.signature.as_str()),
    ] {
        std::fs::write(&path, text).map_err(|failure| {
            error(
                UpdateProblem::Disk,
                format!("writing {}: {failure}", path.display()),
            )
        })?;
    }
    Ok(())
}

/// A kept proof file's bytes, at most [`MAX_SMALL_BYTES`] and one past it; a missing one means the program was
/// never proven.
fn read_kept(path: &Path) -> Result<Vec<u8>, UpdateError> {
    let mut data = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_SMALL_BYTES + 1).read_to_end(&mut data))
        .map_err(|failure| {
            let problem = if failure.kind() == std::io::ErrorKind::NotFound {
                UpdateProblem::Unsigned
            } else {
                UpdateProblem::Disk
            };
            error(problem, format!("{}: {failure}", path.display()))
        })?;
    Ok(data)
}

/// Checks `program` against the proof kept beside it ([`prove_copy`]).
pub(super) fn recheck(keys: &[String], version: &str, program: &Path) -> Result<(), UpdateError> {
    prove_copy(keys, version, program, program)
}

/// Checks `copy`, a copy of the prepared program `kept`, against the proof kept beside `kept`: the signature is a trusted key's, its trusted comment names
/// `version`'s build and the kept checksum, the file's BLAKE3 hash is that checksum, the signature covers its
/// bytes and it is a Windows program.
pub fn prove_copy(
    keys: &[String],
    version: &str,
    kept: &Path,
    copy: &Path,
) -> Result<(), UpdateError> {
    let Some(parsed) = version_or_none(version) else {
        return Err(error(
            UpdateProblem::Damaged,
            format!("{version:?} is not a version"),
        ));
    };
    let name = Build::of_kept(kept).asset(&parsed, TARGET);
    let digest = hash_in(&read_kept(&beside(kept, CHECKSUM_KEPT))?).ok_or_else(|| {
        error(
            UpdateProblem::Damaged,
            format!("{}: no BLAKE3 hash kept beside it", kept.display()),
        )
    })?;
    let signature = read_kept(&beside(kept, SIGNATURE_KEPT))?;
    let comment = minisign::comment(&parsed, &name, &digest);
    let accepted = minisign::accept(keys, &comment, &String::from_utf8_lossy(&signature)).map_err(
        |refusal| {
            let detail = format!("{}: {}", kept.display(), why(&refusal));
            error(UpdateProblem::Unsigned, detail)
        },
    )?;
    let (head, hashes) = hashed(copy)?;
    if hashes.checksum != digest {
        tracing::warn!(target: LOG, "{} changed since it was checked: expected {digest}, got {}", copy.display(), hashes.checksum);
        return Err(error(
            UpdateProblem::Damaged,
            format!("{}: checksum mismatch", copy.display()),
        ));
    }
    accepted.verify_file(&hashes.prehash).map_err(|_| {
        let detail = format!("{}: the signature doesn't cover it", copy.display());
        error(UpdateProblem::Unsigned, detail)
    })?;
    if !is_program(&head) {
        return Err(error(
            UpdateProblem::Damaged,
            format!("{} is not a Windows program", copy.display()),
        ));
    }
    Ok(())
}

/// `program`'s first two bytes and both its hashes, read in chunks.
fn hashed(program: &Path) -> Result<(Vec<u8>, crate::signature::hashes::Hashes), UpdateError> {
    let unreadable = |failure: std::io::Error| {
        error(
            UpdateProblem::Damaged,
            format!("{}: {failure}", program.display()),
        )
    };
    let mut file = File::open(program).map_err(unreadable)?;
    let mut hasher = FileHasher::default();
    let mut buffer = vec![0_u8; CHUNK];
    let mut head = Vec::new();
    loop {
        let count = file.read(&mut buffer).map_err(unreadable)?;
        if count == 0 {
            return Ok((head, hasher.finish()));
        }
        if head.len() < 2 {
            head.extend(buffer[..count].iter().take(2 - head.len()));
        }
        hasher.update(&buffer[..count]);
    }
}
