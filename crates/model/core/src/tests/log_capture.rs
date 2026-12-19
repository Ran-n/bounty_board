/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:52:12.323442
+ Revised: 	2026/12/15 13:52:12.323442
*/

//! The log capture the tests share: what is logged on the thread is kept, flushing it keeps it as it is.

use crate::log_capture::{Buffer, logs, logs_at};
use std::io::Write;

#[test]
fn unit_the_capture_keeps_the_lines_of_its_level_and_flushing_changes_nothing() {
    let ((), logged) = logs(|| tracing::error!(target: "bounty_board::test", "kept"));
    assert!(logged.contains("kept"), "{logged}");
    let ((), quiet) = logs_at(tracing::Level::ERROR, || {
        tracing::info!(target: "bounty_board::test", "left out");
    });
    assert!(quiet.is_empty(), "{quiet}");
    let mut buffer = Buffer::default();
    assert_eq!(buffer.write(b"line").ok(), Some(4));
    assert!(buffer.flush().is_ok());
}
