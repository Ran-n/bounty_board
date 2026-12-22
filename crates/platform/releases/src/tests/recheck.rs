/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:53:24.828852
+ Revised: 	2026/12/22 15:53:24.828852
*/

//! A prepared program proven again against the release's proof kept beside it: as downloaded it passes; changed,
//! without its proof, or with another version's proof, it is refused.

use super::release_world::{World, program};
use bounty_board_update::{UpdateDownloader, UpdateProblem};
use std::fs;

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
