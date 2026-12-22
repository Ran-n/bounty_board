/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:25:04.907192
+ Revised: 	2026/12/22 18:28:17.131857
*/

//! The data folder the last 0.x left as a run of the app's executable gets it ([`left_by_0x`]), and what that run
//! must have left once it ended: the hand-over said in its log, which goes on after the 0.x copy's lines, and
//! everything [`check::assert_kept`] checks.

use super::check;
use rusqlite::Connection;
use serde_json::json;
use std::{fs, path::Path};

/// Writes into `data` the folder 0.x `version` left ([`check::left_by_0x`]), its arms for automatic entries (0.19's) dropped,
/// as a run of the 0.x copy would have dropped them by now: each is for an event of October or November 2026, long
/// started. Left in, the app's executable would drop them at its start and alert each player through their channels,
/// and a person's run would read the user's own credential store to send them. The in-process hand-over test keeps
/// them and compares their take-over row by row.
pub fn left_by_0x(data: &Path, version: &str) {
    check::left_by_0x(data, version);
    if check::revision_left_by(version) != "0015" {
        return; // 0.15 to 0.18 had no automatic entries (0014 brought them)
    }
    let connection = Connection::open(data.join(check::DATABASE)).expect("the 0.x database opens");
    let dropped = connection
        .execute(&format!("DELETE FROM {}", check::ARMS), [])
        .expect("the arms of started events dropped");
    assert!(dropped > 0, "the 0.x file held arms");
}

/// The data folder `data` once a run of the app's executable on it, from a folder [`left_by_0x`] wrote, has ended.
pub fn assert_taken_over(data: &Path) {
    let log = fs::read(data.join("logs/bounty_board.log")).expect("the log");
    let text = String::from_utf8_lossy(&log);
    assert!(text.contains(check::TAKEN_OVER), "{text}");
    let old = fs::read(check::data_fixture().join("logs/bounty_board.log")).expect("the 0.x log");
    assert!(
        log.starts_with(&old) && log.len() > old.len(),
        "the 0.x log goes on: {text}"
    );
    let mut python = check::python_tables();
    python[check::ARMS]["rows"] = json!([]);
    check::assert_kept(data, python);
}
