/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.773218
+ Revised: 	2026/12/15 20:49:53.773218
*/

//! Waiting for a process to end (`tests/adapters/windows/test_update_install.py`, the `wait_for_exit` cases).

use crate::update::{Kernel, SystemKernel, wait_for_exit};
use bounty_board_core::log_capture::logs_at;
use std::{process::Command, time::Duration};
use tracing::Level;

pub(super) fn sleeper(seconds: u32) -> std::process::Child {
    // `ping` to this computer itself, once a second: a process that runs for a known time without the network.
    Command::new("ping")
        .args(["-n", &(seconds + 1).to_string(), "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn test_a_process_that_ends_is_seen_to_end() {
    let mut child = sleeper(0);
    assert!(wait_for_exit(
        child.id(),
        Duration::from_secs(10),
        &SystemKernel
    ));
    child.wait().unwrap();
}

#[test]
fn test_a_process_still_running_is_waited_for_only_as_long_as_asked() {
    let mut child = sleeper(30);
    assert!(!wait_for_exit(
        child.id(),
        Duration::from_millis(200),
        &SystemKernel
    ));
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn test_a_process_already_gone_counts_as_ended() {
    let mut child = sleeper(0);
    let pid = child.id();
    child.wait().unwrap();
    assert!(wait_for_exit(pid, Duration::from_secs(1), &SystemKernel));
}

#[test]
fn test_the_system_process_is_never_counted_as_gone() {
    // PID 4 is the System process: refused to a plain account, watched (and still running) by an administrator.
    assert!(!wait_for_exit(4, Duration::from_millis(100), &SystemKernel));
}

/// A kernel that refuses to open any process with "access denied", as Windows answers for a protected one.
struct RefusingKernel;

impl Kernel for RefusingKernel {
    fn open(&self, _pid: u32) -> Result<isize, u32> {
        Err(5)
    }

    fn wait(&self, _handle: isize, _timeout: Duration) -> bool {
        panic!("no handle was opened, so nothing to wait for")
    }

    fn close(&self, _handle: isize) {
        panic!("no handle was opened, so nothing to close")
    }
}

#[test]
fn regression_a_process_windows_wont_let_us_watch_is_not_counted_as_gone() {
    // Being refused says nothing about the process having ended.
    let (gone, logs) = logs_at(Level::ERROR, || {
        wait_for_exit(4, Duration::from_millis(100), &RefusingKernel)
    });
    assert!(!gone);
    assert!(
        logs.contains("could not watch process 4 (error 5)"),
        "{logs}"
    );
}

#[test]
fn test_a_process_id_that_was_never_used_counts_as_ended() {
    assert!(wait_for_exit(
        0x7FFF_FFF0,
        Duration::from_millis(100),
        &SystemKernel
    ));
}
