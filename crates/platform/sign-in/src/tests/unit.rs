/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.575684
+ Revised: 	2026/12/16 03:56:14.439831
*/

//! The window's failure paths the use case tests pass by: a child process whose pipes, exit or end fail, a log
//! that can't be opened or measured, and messages that aren't objects.

use crate::process::{Listen, Outcome, Shared, WindowLog, end, listen, rotate, start};
use bounty_board_core::log_capture::logs_at;
use serde_json::json;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::Level;

use super::fakes::{Faulty, FaultySpawner, Step, spawner};

const WHAT: &str = "test window";

#[test]
fn unit_a_window_that_cant_start_says_why() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join("w.log");
    let command = ["app.exe".to_owned()];
    let refused = FaultySpawner {
        make: Faulty::default,
        refused: true,
    };
    assert!(start(&refused, &command, &json!({}), WindowLog::new(&log)).is_err());
    // no input: the window is ended, and an end that fails is logged
    let no_input = spawner(|| Faulty::failing(Step::Kill));
    let (started, logged) = logs_at(Level::ERROR, || {
        start(&no_input, &command, &json!({}), WindowLog::new(&log))
    });
    assert_eq!(
        started.err().map(|e| e.to_string()).as_deref(),
        Some("the window has no input")
    );
    assert!(
        logged.contains("could not end a window that took no settings: kill refused"),
        "{logged}"
    );
}

#[test]
fn unit_a_log_that_cant_be_made_stops_the_start() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a file");
    std::fs::write(&file, b"").unwrap();
    let command = ["app.exe".to_owned()];
    let working = spawner(|| Faulty {
        input: Some(()),
        fails: None,
    });
    // its folder is a file
    assert!(
        start(
            &working,
            &command,
            &json!({}),
            WindowLog::new(&file.join("w.log"))
        )
        .is_err()
    );
    // the log is a folder
    assert!(
        start(
            &working,
            &command,
            &json!({}),
            WindowLog::new(folder.path())
        )
        .is_err()
    );
}

#[test]
fn unit_a_log_whose_size_cant_be_read_is_left_alone() {
    let (_, logged) = logs_at(Level::WARN, || {
        rotate(std::path::Path::new("bad\0name.log"), 1)
    });
    assert!(
        logged.contains("could not read the size of the window log"),
        "{logged}"
    );
}

#[test]
fn unit_a_window_whose_state_cant_be_read_is_waited_on_until_stopped() {
    let child: Shared = Arc::new(Mutex::new(Some(Box::new(Faulty::failing(Step::Poll)))));
    let (_keep, messages) = mpsc::channel();
    let calls = Mutex::new(0);
    let stop = || {
        let mut calls = calls.lock().unwrap();
        *calls += 1;
        *calls > 2
    };
    let how = Listen {
        poll: Duration::from_millis(1),
        stop: &stop,
        what: WHAT,
    };
    let (found, logged) = logs_at(Level::ERROR, || listen(&child, &messages, &how));
    assert_eq!(found, None);
    assert!(
        logged.contains("could not see whether the test window is still open: poll refused"),
        "{logged}"
    );
}

#[test]
fn unit_a_window_gone_from_the_app_counts_as_ended_and_a_stop_meanwhile_wins() {
    let child: Shared = Arc::new(Mutex::new(None));
    let (_keep, messages) = mpsc::channel();
    let never = || false;
    let how = Listen {
        poll: Duration::from_millis(1),
        stop: &never,
        what: WHAT,
    };
    assert_eq!(listen(&child, &messages, &how), Some(Outcome::Exited(-1)));
    let calls = Mutex::new(0);
    // stopped while the last answer was awaited
    let second = || {
        let mut calls = calls.lock().unwrap();
        *calls += 1;
        *calls > 1
    };
    let how = Listen {
        poll: Duration::from_millis(1),
        stop: &second,
        what: WHAT,
    };
    assert_eq!(listen(&child, &messages, &how), None);
}

#[test]
fn unit_an_end_that_fails_is_logged() {
    let mut stuck = Faulty::failing(Step::Wait);
    let (_, logged) = logs_at(Level::WARN, || end(&mut stuck, Duration::ZERO, WHAT));
    assert!(
        logged.contains("could not wait for the test window to close: wait refused"),
        "{logged}"
    );
    assert!(
        logged.contains("could not end the test window: wait refused"),
        "{logged}"
    );
    let mut lingering = Faulty::default();
    let (_, logged) = logs_at(Level::ERROR, || end(&mut lingering, Duration::ZERO, WHAT));
    assert!(
        logged.contains("could not end the test window: still running after 5 s"),
        "{logged}"
    );
}

#[test]
fn unit_a_window_with_no_output_is_ended_and_said_so() {
    let folder = tempfile::tempdir().unwrap();
    let working = Arc::new(spawner(|| Faulty {
        input: Some(()),
        fails: None,
    }));
    let window = crate::sign_in::AppSignInWindow::new(
        Arc::new(|| vec!["app.exe".to_owned()]),
        Arc::new(super::app_window::look),
        folder.path().join("profile"),
        folder.path().join("w.log"),
    )
    .with_options(crate::sign_in::Options {
        spawner: working,
        ..crate::sign_in::Options::default()
    });
    let refused = bounty_board_entries::SignInWindow::capture(&window, None).unwrap_err();
    assert_eq!(
        refused.0,
        "could not start the TCG+ window: the window has no output"
    );
}

/// A script's value that never came, or isn't JSON, is `null` and logged (the Python `evaluate`'s "script not run
/// yet"), never dropped without a word.
#[cfg(windows)]
#[test]
fn unit_a_script_value_that_cant_be_read_is_null_and_logged() {
    use crate::engine::proxy::script_value;
    use std::sync::mpsc::RecvTimeoutError;
    assert_eq!(script_value(Ok("{\"a\": 1}".to_owned())), json!({"a": 1}));
    let cases = [
        (
            Err(RecvTimeoutError::Timeout),
            "script not run yet: timed out",
        ),
        (
            Err(RecvTimeoutError::Disconnected),
            "script not run yet: channel is empty and sending half is closed",
        ),
        (
            Ok("not json".to_owned()),
            "script not run yet: its value is not JSON (expected ident",
        ),
    ];
    for (answer, said) in cases {
        let (value, logged) = logs_at(Level::DEBUG, || script_value(answer));
        assert_eq!(value, serde_json::Value::Null);
        assert!(logged.contains(said), "{logged}");
    }
}

/// A window that can't be put in its job is ended; when that fails too, it is logged.
#[test]
fn unit_a_window_outside_its_job_that_cant_be_ended_is_logged() {
    let (_, logged) = logs_at(Level::ERROR, || {
        crate::process::ended_outside_job(Ok(()));
    });
    assert!(logged.is_empty(), "{logged}");
    let refused = std::io::Error::other("access denied");
    let (_, logged) = logs_at(Level::ERROR, || {
        crate::process::ended_outside_job(Err(refused));
    });
    assert!(
        logged.contains("could not end a window outside its job: access denied"),
        "{logged}"
    );
}

#[cfg(windows)]
#[test]
fn unit_a_failed_windows_call_is_an_error() {
    assert!(crate::process::succeeded(1).is_ok());
    assert!(crate::process::succeeded(0).is_err());
}

/// The window's start with no input: it is ended (that working, nothing is logged) and the start fails.
#[test]
fn unit_a_window_that_takes_no_settings_is_ended() {
    let folder = tempfile::tempdir().unwrap();
    let no_input = spawner(Faulty::default);
    let (started, logged) = logs_at(Level::ERROR, || {
        start(
            &no_input,
            &["app.exe".to_owned()],
            &json!({}),
            WindowLog::new(&folder.path().join("w.log")),
        )
    });
    assert_eq!(
        started.err().map(|e| e.to_string()).as_deref(),
        Some("the window has no input")
    );
    assert!(logged.is_empty(), "{logged}");
}

/// A press on the page's title bar starts the system's drag; one that can't (no such window) is logged.
#[cfg(windows)]
#[test]
fn unit_a_drag_the_window_cant_start_is_logged() {
    use crate::engine::window::drag;
    // no window: the press goes to this thread's own queue, which takes it
    let (_, logged) = logs_at(Level::ERROR, || drag(std::ptr::null_mut()));
    assert!(logged.is_empty(), "{logged}");
    let gone = std::ptr::without_provenance_mut(0x7fff_fff0);
    let (_, logged) = logs_at(Level::ERROR, || drag(gone));
    assert!(
        logged.contains("could not start dragging the window"),
        "{logged}"
    );
}
