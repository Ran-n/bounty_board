/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:53:24.828852
+ Revised: 	2026/12/23 00:03:29.489501
*/

//! A prepared program proven again against the release's proof kept beside it: as downloaded it passes; changed,
//! without its proof, or with another version's proof, it is refused.

use super::release_world::{World, checksum, program, signed};
use bounty_board_update::{
    Body, FetchError, ReleaseFiles, UpdateDownloader, UpdateProblem, VerifiedDownloader,
    names::EXECUTABLE, signature::test_keys,
};
use std::{fs, path::PathBuf};

fn downloaded() -> (World, std::path::PathBuf) {
    let world = World::new();
    world.serve(&program());
    let kept = world.fetch().unwrap();
    (world, kept)
}

#[test]
fn test_a_program_as_downloaded_proves_again() {
    let (world, kept) = downloaded();
    world.downloader.recheck("0.17.0", &kept).unwrap();
}

#[test]
fn regression_a_changed_byte_after_the_download_is_refused() {
    let (world, kept) = downloaded();
    let mut bytes = fs::read(&kept).unwrap();
    bytes[100] ^= 1;
    fs::write(&kept, bytes).unwrap();
    let error = world.downloader.recheck("0.17.0", &kept).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
}

#[test]
fn regression_a_program_without_its_signature_is_refused() {
    let (world, kept) = downloaded();
    fs::remove_file(kept.with_file_name("bounty-board.exe.minisig")).unwrap();
    let error = world.downloader.recheck("0.17.0", &kept).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
}

#[test]
fn regression_a_checksum_swapped_for_the_files_own_is_refused_by_the_signature() {
    // Someone who rewrites the file and its `.b3` together still can't sign it.
    let (world, kept) = downloaded();
    let other = b"MZ someone else's program".to_vec();
    fs::write(&kept, &other).unwrap();
    let line = format!(
        "{}  bounty-board-0.17.0-windows-x86_64-portable.exe\n",
        blake3::hash(&other).to_hex()
    );
    fs::write(kept.with_file_name("bounty-board.exe.b3"), line).unwrap();
    let error = world.downloader.recheck("0.17.0", &kept).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
}

#[test]
fn regression_a_program_kept_under_another_versions_folder_is_refused() {
    let (world, kept) = downloaded();
    let error = world.downloader.recheck("9.9.9", &kept).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
}

/// A folder holding `content` as a prepared program, with the `.b3` line `b3` and the `.minisig` `signature`
/// written beside it as the download keeps them.
fn kept_by_hand(content: &[u8], b3: &str, signature: &str) -> (tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join(EXECUTABLE);
    fs::write(&program, content).unwrap();
    fs::write(program.with_file_name("bounty-board.exe.b3"), b3).unwrap();
    fs::write(
        program.with_file_name("bounty-board.exe.minisig"),
        signature,
    )
    .unwrap();
    (folder, program)
}

#[test]
fn unit_a_folder_name_that_is_no_version_is_refused_before_anything_is_read() {
    let (world, kept) = downloaded();
    let error = world
        .downloader
        .recheck("not a version", &kept)
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
    assert!(error.to_string().contains("is not a version"), "{error}");
}

#[test]
fn regression_a_kept_checksum_without_a_hash_is_refused() {
    let (world, kept) = downloaded();
    fs::write(kept.with_file_name("bounty-board.exe.b3"), "not a hash\n").unwrap();
    let error = world.downloader.recheck("0.17.0", &kept).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
    assert!(error.to_string().contains("no BLAKE3 hash kept"), "{error}");
}

#[test]
fn regression_a_kept_checksum_that_cant_be_read_is_a_disk_problem() {
    let (world, kept) = downloaded();
    let b3 = kept.with_file_name("bounty-board.exe.b3");
    fs::remove_file(&b3).unwrap();
    fs::create_dir(&b3).unwrap();
    let error = world.downloader.recheck("0.17.0", &kept).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Disk, "{error}");
}

#[test]
fn regression_a_program_gone_from_beside_its_proof_is_refused() {
    let (world, kept) = downloaded();
    fs::remove_file(&kept).unwrap();
    let error = world.downloader.recheck("0.17.0", &kept).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
}

#[test]
fn regression_a_signature_over_other_bytes_with_this_files_checksum_is_refused() {
    // The trusted comment names this file's checksum, but the signature covers someone else's bytes.
    let content = program();
    let b3 = checksum(&content);
    let (_folder, kept) = kept_by_hand(&content, &b3, &signed(&b3, b"MZ other bytes"));
    let error = World::new()
        .downloader
        .recheck("0.17.0", &kept)
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
    assert!(error.to_string().contains("doesn't cover it"), "{error}");
}

#[test]
fn regression_a_signed_file_that_is_no_windows_program_is_refused() {
    let content = b"#!/bin/sh signed, but no program".to_vec();
    let b3 = checksum(&content);
    let (_folder, kept) = kept_by_hand(&content, &b3, &signed(&b3, &content));
    let error = World::new()
        .downloader
        .recheck("0.17.0", &kept)
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
    assert!(
        error.to_string().contains("is not a Windows program"),
        "{error}"
    );
}

#[test]
fn regression_a_download_whose_proof_cant_be_kept_is_not_kept_either() {
    let world = World::new();
    world.serve(&program());
    fs::create_dir_all(world.target().join("bounty-board.exe.b3")).unwrap();
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Disk, "{error}");
    assert!(
        !world.target().join(EXECUTABLE).exists(),
        "a program without its proof would be refused at its next use"
    );
}

#[test]
fn test_the_proving_downloader_rechecks_through_the_port_too() {
    struct NoFiles;
    impl ReleaseFiles for NoFiles {
        fn open(&self, url: &str) -> Result<Body, FetchError> {
            Err(FetchError(format!("{url}: not served")))
        }

        fn shown(&self, url: &str) -> String {
            url.to_owned()
        }
    }
    let (_world, kept) = downloaded();
    let port: &dyn UpdateDownloader = &VerifiedDownloader::new(NoFiles, vec![test_keys().1]);
    port.recheck("0.17.0", &kept).unwrap();
    let error = port.recheck("9.9.9", &kept).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unsigned, "{error}");
}
