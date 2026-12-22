/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.865634
+ Revised: 	2026/12/22 02:54:16.859595
*/

//! The programs a release ships, as Windows sees them: each carries the app's icon (resource 1, which gpui's window
//! and Explorer show) and the crate's version in its version resource, and `bounty-board.exe` runs on its own from an
//! empty folder, as the portable download does, answering `--version` with the version the installer records.

#![cfg(windows)]

use bounty_board_core::SCRATCH_PC_ENV;
use bounty_board_windows::ScratchPc;
use bounty_board_windows::packaged::file_version;
use std::{path::Path, process::Command};
use windows_sys::Win32::{
    Foundation::FreeLibrary,
    System::LibraryLoader::{FindResourceW, LOAD_LIBRARY_AS_DATAFILE, LoadLibraryExW},
};

const PROGRAMS: [&str; 2] = [
    env!("CARGO_BIN_EXE_bounty-board"),
    env!("CARGO_BIN_EXE_pythonw"),
];
/// `RT_GROUP_ICON`: an icon with its frames.
const GROUP_ICON: u16 = 14;

/// Whether `program` holds icon resource `id`.
fn has_icon(program: &Path, id: u16) -> bool {
    let name: Vec<u16> = program
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: a NUL-ended path; loaded as data only, nothing of it runs.
    let module = unsafe {
        LoadLibraryExW(
            name.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_AS_DATAFILE,
        )
    };
    assert!(!module.is_null(), "{} loads as data", program.display());
    // SAFETY: integer resource ids, as MAKEINTRESOURCE passes them.
    let found = unsafe {
        FindResourceW(
            module,
            usize::from(id) as *const u16,
            usize::from(GROUP_ICON) as *const u16,
        )
    };
    // SAFETY: the module loaded above, freed once.
    unsafe { FreeLibrary(module) };
    !found.is_null()
}

/// The crate's version as Windows' version fields hold it: numbers only.
fn numeric_version() -> String {
    let version = env!("CARGO_PKG_VERSION");
    version
        .split(['-', '+'])
        .next()
        .unwrap_or(version)
        .to_owned()
}

#[test]
fn unit_every_shipped_program_carries_the_icon_and_the_version() {
    for program in PROGRAMS.map(Path::new) {
        assert!(
            has_icon(program, 1),
            "{} has the app's icon",
            program.display()
        );
        assert_eq!(
            file_version(program),
            Some(numeric_version()),
            "{}",
            program.display()
        );
    }
}

#[test]
fn entry_point_the_program_runs_alone_from_an_empty_folder() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let portable = folder.path().join("bounty-board-portable.exe");
    std::fs::copy(PROGRAMS[0], &portable).expect("the program is copied");
    let pc = ScratchPc::new();
    let answer = Command::new(&portable)
        .env(SCRATCH_PC_ENV, pc.run())
        .arg("--version")
        .current_dir(folder.path())
        .output()
        .expect("it starts");
    assert!(answer.status.success(), "{answer:?}");
    let text = String::from_utf8_lossy(&answer.stdout);
    assert_eq!(
        text.trim(),
        format!("Bounty Board {}", env!("CARGO_PKG_VERSION"))
    );
    let left: Vec<_> = std::fs::read_dir(folder.path())
        .expect("the folder")
        .collect();
    assert_eq!(left.len(), 1, "--version writes nothing beside the program");
}
