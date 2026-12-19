/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 03:01:29.408338
+ Revised: 	2026/12/16 03:56:14.489146
*/

//! The window's answers read: lines that are no object, blank, too long or cut short by the window's end, a
//! pipe that breaks, and an answer that comes after the app stopped listening.

use crate::process::read_messages;
use bounty_board_core::log_capture::logs_at;
use std::io::{self, Read};
use std::sync::mpsc;
use tracing::Level;

const WHAT: &str = "test window";

/// A reader whose output breaks after its first line.
struct Breaking(Option<&'static [u8]>);

impl Read for Breaking {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self.0.take() {
            Some(bytes) => {
                buffer[..bytes.len()].copy_from_slice(bytes);
                Ok(bytes.len())
            }
            None => Err(io::Error::other("pipe broken")),
        }
    }
}

#[test]
fn unit_messages_that_are_no_object_or_come_late_are_logged() {
    let lines = b"null\ntrue\n\"text\"\n[1]\n{\"a\": 1}\n";
    let (send, heard) = mpsc::channel();
    drop(heard);
    let (_, logged) = logs_at(Level::DEBUG, || {
        read_messages(&lines[..], WHAT, 1000, &send)
    });
    for kind in ["null", "a boolean", "a text", "a list"] {
        assert!(
            logged.contains(&format!("that is {kind}, not an object")),
            "{logged}"
        );
    }
    assert!(
        logged.contains("the test window's answer came after the app stopped listening"),
        "{logged}"
    );
    let (send, _heard) = mpsc::channel();
    let (_, logged) = logs_at(Level::WARN, || {
        read_messages(Breaking(Some(b"{}\n")), WHAT, 1000, &send)
    });
    assert!(
        logged.contains("unreadable message from the test window: pipe broken"),
        "{logged}"
    );
}

#[test]
fn unit_blank_and_unfinished_long_lines_are_passed_over() {
    let (send, heard) = mpsc::channel();
    let output = b"  \n{\"a\": 1}\n{\"too\": \"long for the limit\"}";
    let (_, logged) = logs_at(Level::WARN, || read_messages(&output[..], WHAT, 12, &send));
    assert_eq!(heard.try_iter().count(), 1);
    assert!(
        logged.contains("ignored a message over 12 bytes from the test window"),
        "{logged}"
    );
    let (_, logged) = logs_at(Level::WARN, || {
        read_messages(&b"7\n{}"[..], WHAT, 12, &send)
    });
    // the last line, cut short by the window's end, still counts
    assert_eq!(heard.try_iter().count(), 1);
    assert!(
        logged.contains("that is a number, not an object"),
        "{logged}"
    );
}
