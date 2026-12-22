/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.958933
+ Revised: 	2026/12/22 02:54:12.450936
*/

//! The bridge zip's `pythonw.exe` as a 0.x copy starts it: a real process, on a scratch data folder, whose update
//! can't be finished (the unpacked version is missing). It must log to the data folder, put the old version back,
//! record why for the next start and end with code 1; asked for nothing, it does nothing and says so. What it can't
//! log (a data folder it can't use, a log it can't open) it says on its error output, which a box replaces when
//! nothing reads it.

#![cfg(windows)]

use bounty_board_core::SCRATCH_PC_ENV;
use bounty_board_windows::ScratchPc;
use std::{fs, path::Path, process::Command};

const HELPER: &str = env!("CARGO_BIN_EXE_pythonw");

/// The id of a process that has already ended, as the 0.x app is once it has quit.
fn ended_pid() -> u32 {
    let mut child = Command::new("cmd.exe")
        .args(["/c", "exit 0"])
        .spawn()
        .expect("cmd starts");
    let pid = child.id();
    child.wait().expect("it ends");
    pid
}

fn helper(home: &Path, pc: &ScratchPc) -> Command {
    let mut command = Command::new(HELPER);
    command
        .env("BOUNTY_BOARD_HOME", home)
        .env_remove("LOG_LEVEL")
        .env(SCRATCH_PC_ENV, pc.run());
    command
}

fn log(home: &Path) -> String {
    fs::read_to_string(home.join("logs").join("bounty_board.log")).unwrap_or_default()
}

#[test]
fn entry_point_an_update_that_cant_be_finished_puts_the_old_version_back_and_says_why() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let (home, target) = (scratch.path().join("data"), scratch.path().join("app"));
    fs::create_dir_all(&target).unwrap();
    // Not a program: starting the old version again fails too, and is logged.
    fs::write(target.join("bounty-board.exe"), "old").unwrap();
    let source = home.join("updates").join("9.9.0").join("app");
    let pid = ended_pid().to_string();
    let pc = ScratchPc::new();
    let done = helper(&home, &pc)
        .args(["-m", "bounty_board", "--finish-update", "--source"])
        .arg(&source)
        .arg("--target")
        .arg(&target)
        .args(["--wait-pid", &pid, "--from-version", "0.19.0"])
        .output()
        .expect("the helper starts");
    assert_eq!(done.status.code(), Some(1), "{done:?}");
    assert_eq!(
        fs::read(target.join("bounty-board.exe")).unwrap(),
        b"old",
        "the old version is back"
    );
    let result = fs::read_to_string(home.join("updates").join("result.json"))
        .expect("the failure is recorded");
    assert!(
        result.contains("\"ok\":false") && result.contains("\"version\":\"9.9.0\""),
        "{result}"
    );
    let log = log(&home);
    assert!(log.contains("update helper started (pid "), "{log}");
    assert!(log.contains("the update to 9.9.0 failed"), "{log}");
    assert!(
        !home.join("instance.lock").exists(),
        "no instance lock is taken"
    );
}

#[test]
fn entry_point_asked_for_nothing_it_does_nothing_and_says_so() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let home = scratch.path().join("data");
    let pc = ScratchPc::new();
    let done = helper(&home, &pc).output().expect("the helper starts");
    assert_eq!(done.status.code(), Some(2));
    assert!(log(&home).contains("only finishes an update from a 0.x copy"));
}

/// The helper asked to finish an update into `target` from a version unpacked under `home`, by an app that has quit.
fn finishing(home: &Path, target: &Path, pc: &ScratchPc) -> Command {
    let pid = ended_pid().to_string();
    let mut command = helper(home, pc);
    command
        .args(["-m", "bounty_board", "--finish-update", "--source"])
        .arg(home.join("updates").join("9.9.0").join("app"))
        .arg("--target")
        .arg(target)
        .args(["--wait-pid", &pid, "--from-version", "0.19.0"]);
    command
}

#[test]
fn regression_entry_point_a_data_folder_it_cant_use_is_said_and_the_app_is_left_alone() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let (home, target) = (scratch.path().join("data"), scratch.path().join("app"));
    fs::write(&home, "not a folder").unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("bounty-board.exe"), "old").unwrap();
    // Its error output is read here, so no box waits for a click; a 0.x copy gives it none, and the box says it.
    let pc = ScratchPc::new();
    let done = finishing(&home, &target, &pc)
        .output()
        .expect("the helper starts");
    assert_eq!(done.status.code(), Some(1), "{done:?}");
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(
        said.contains("Bounty Board's update helper can't use its data folder: "),
        "{said}"
    );
    assert_eq!(
        fs::read(target.join("bounty-board.exe")).unwrap(),
        b"old",
        "nothing was moved"
    );
}

#[test]
fn regression_entry_point_a_log_it_cant_open_is_said_and_the_work_still_runs() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let (home, target) = (scratch.path().join("data"), scratch.path().join("app"));
    fs::create_dir_all(&home).unwrap();
    // A file where the log folder goes: the data folder is usable, its log isn't.
    fs::write(home.join("logs"), "not a folder").unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("bounty-board.exe"), "old").unwrap();
    let pc = ScratchPc::new();
    let done = finishing(&home, &target, &pc)
        .output()
        .expect("the helper starts");
    assert_eq!(done.status.code(), Some(1), "{done:?}");
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(
        said.contains("Bounty Board's update helper couldn't open its log: "),
        "{said}"
    );
    let result = fs::read_to_string(home.join("updates").join("result.json"))
        .expect("the failed swap is still recorded for the next start");
    assert!(result.contains("\"version\":\"9.9.0\""), "{result}");
}
