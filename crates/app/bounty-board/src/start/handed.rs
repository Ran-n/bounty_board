/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.502728
+ Revised: 	2026/12/21 16:53:02.870968
*/

//! What a start is handed by whoever started it, read once at the very start of `main` and taken out of the
//! environment there, before any thread or child process exists: a web window, the update helper or a version started
//! later must not inherit an update's flags, or a second window would wait for a process or say it was updated too.

use crate::options::Start;
use bounty_board_windows::{packaged::WAIT_PID_ENV, started_minimized, updated_from, waits_for};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed {
    /// When the program started, which the uptime is counted from.
    pub started: Instant,
    /// The copy an update replaced, still quitting (`BOUNTY_BOARD_WAIT_PID`): it holds the lock until it is gone.
    pub wait_pid: Option<u32>,
    /// What `BOUNTY_BOARD_WAIT_PID` held when it wasn't a process id: read before any log is open, so it is said once
    /// the log is ([`crate::start::World::write_header`]).
    pub not_a_pid: Option<String>,
    /// The version an update replaced (`BOUNTY_BOARD_UPDATED_FROM`), which the window says once.
    pub updated_from: Option<String>,
    /// [`Start::Minimized`] when a 0.x logon entry started it for the tray, with `BOUNTY_BOARD_MINIMIZED=1` instead
    /// of `--minimized`.
    pub start: Start,
}

impl Handed {
    /// Read and remove what the environment hands this start. Called once, before anything starts a thread.
    pub fn take(started: Instant) -> Self {
        let start = if started_minimized() {
            Start::Minimized
        } else {
            Start::Shown
        };
        let raw = std::env::var(WAIT_PID_ENV).ok();
        let wait_pid = waits_for();
        Self {
            started,
            wait_pid,
            not_a_pid: raw.filter(|_| wait_pid.is_none()),
            updated_from: updated_from(),
            start,
        }
    }

    /// A start handed nothing.
    pub fn nothing(started: Instant) -> Self {
        Self {
            started,
            wait_pid: None,
            not_a_pid: None,
            updated_from: None,
            start: Start::Shown,
        }
    }
}
