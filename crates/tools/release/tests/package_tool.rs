/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.705766
+ Revised: 	2026/12/21 15:07:45.727073
*/

//! `bounty-board-package` as the release steps run it: a real process, its environment, its words.

use std::process::Command;

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_bounty-board-package"))
}

#[test]
fn test_the_key_is_read_from_the_real_environment_when_none_is_given() {
    let folder = tempfile::tempdir().unwrap();
    let done = tool()
        .args(["sign", "--dist"])
        .arg(folder.path())
        .env_remove("BOUNTY_BOARD_MINISIGN_KEY")
        .env_remove("BOUNTY_BOARD_SIGNING_KEY")
        .output()
        .unwrap();
    assert!(!done.status.success());
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(
        said.contains("signing failed: BOUNTY_BOARD_MINISIGN_KEY is not set"),
        "{said}"
    );
}

#[test]
fn entry_point_a_wrong_command_line_prints_the_usage() {
    let done = tool().arg("publish").output().unwrap();
    assert!(!done.status.success());
    assert!(String::from_utf8_lossy(&done.stderr).starts_with("Usage:"));
}

#[test]
fn entry_point_the_release_notes_are_printed_for_this_versions_tag_only() {
    let done = tool().args(["notes", "v0.0.0"]).output().unwrap();
    assert!(!done.status.success());
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(
        said.contains("the tag v0.0.0 doesn't match the version in Cargo.toml"),
        "{said}"
    );
}

#[test]
fn test_the_real_environment_is_searched_by_default() {
    let empty = tempfile::tempdir().unwrap();
    let mut command = tool();
    command
        .args(["build", "--dist"])
        .arg(empty.path().join("dist"))
        .env("PATH", empty.path());
    for home in ["LOCALAPPDATA", "ProgramFiles(x86)", "ProgramFiles"] {
        command.env(home, empty.path());
    }
    let done = command.output().unwrap();
    assert!(!done.status.success());
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(said.contains("build failed: ISCC.exe not found: install Inno Setup 6 (winget install JRSoftware.InnoSetup)"), "{said}");
    assert!(!empty.path().join("dist").exists(), "nothing was built");
}
