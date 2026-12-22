/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.445058
+ Revised: 	2026/12/22 15:53:29.201052
*/

//! The start-up error box: what it asks Windows for, a system without one, and when it is shown
//! (`tests/adapters/windows/test_startup_error.py`).

use super::{ErrorBox, FLAGS, Reading, TITLE, error_output_is_read, report_to, show, show_with};
use bounty_board_core::log_capture::logs_at;
use std::sync::Mutex;

/// A box that writes down what it was asked to show, or can't show any.
#[derive(Default)]
pub struct Recorded {
    pub shown: Mutex<Vec<String>>,
    pub broken: bool,
}

impl ErrorBox for Recorded {
    fn show(&self, text: &str) -> Result<(), String> {
        if self.broken {
            return Err("no user32 here".to_owned());
        }
        self.shown
            .lock()
            .expect("not poisoned")
            .push(text.to_owned());
        Ok(())
    }
}

impl Recorded {
    pub fn shown(&self) -> Vec<String> {
        self.shown.lock().expect("not poisoned").clone()
    }
}

/// The UTF-16 text at `pointer`, up to its NUL.
pub fn read_wide(pointer: *const u16) -> String {
    let mut length = 0;
    // SAFETY: `show_with` passes NUL-terminated buffers that live for the whole call.
    while unsafe { *pointer.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: the `length` units before the NUL, read just above.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(pointer, length) })
}

#[test]
fn test_the_box_is_an_error_box_titled_with_the_app() {
    let calls = Mutex::new(Vec::new());
    let shown = show_with("it broke", |text, title, flags| {
        calls
            .lock()
            .expect("not poisoned")
            .push((read_wide(text), read_wide(title), flags));
        1
    });
    assert_eq!(shown, Ok(()));
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_SETFOREGROUND};
        assert_eq!(FLAGS, MB_ICONERROR | MB_SETFOREGROUND);
    }
    let calls = calls.into_inner().expect("not poisoned");
    assert_eq!(calls, [("it broke".to_owned(), TITLE.to_owned(), FLAGS)]);
    assert_eq!(TITLE, "Bounty Board");
}

#[test]
fn test_a_system_without_the_box_logs_the_text() {
    let broken = Recorded {
        broken: true,
        ..Recorded::default()
    };
    let ((), log) = logs_at(tracing::Level::ERROR, || show(&broken, "it broke"));
    assert!(
        log.contains("could not be shown") && log.contains("it broke"),
        "{log}"
    );
    assert!(log.contains("no user32 here"), "{log}");
    let refused = show_with("it broke", |_, _, _| 0);
    assert!(refused.is_err(), "a box Windows didn't show is an error");
}

#[test]
fn regression_a_failure_is_shown_only_when_no_one_reads_the_error_output() {
    // Started from a shortcut, a bad option or a log that couldn't open ended the app unseen;
    // a test or a script, which reads the output, must never get a box that waits.
    assert_eq!(error_output_is_read(), Reading::Read);
    let error_box = Recorded::default();
    report_to(
        "the reason",
        Some("what the person is told"),
        Reading::Unread,
        &error_box,
    );
    assert_eq!(error_box.shown(), ["what the person is told"]);
    report_to("only the reason", None, Reading::Unread, &error_box);
    assert_eq!(error_box.shown()[1], "only the reason");
}

#[test]
fn test_a_run_from_source_shows_no_box() {
    let error_box = Recorded::default();
    report_to(
        "database is locked",
        Some("told"),
        Reading::Read,
        &error_box,
    );
    assert!(error_box.shown().is_empty());
}
