/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.877350
+ Revised: 	2026/12/15 10:34:29.011606
*/

//! Every way out of the real app ends in the shutdown steps, and leaves nothing behind: no process, no lock,
//! no port file. Ctrl+C and the console's events are unit-tested (`console.rs`): the app has no console.

use super::driver::{self, App, post, send, start};
use std::fs::OpenOptions;
use windows_sys::Win32::UI::WindowsAndMessaging::{WM_CLOSE, WM_ENDSESSION, WM_QUERYENDSESSION};

/// The run ended cleanly: code 0, the steps ran, the lock is free and the port file gone.
fn assert_clean_exit(app: &mut App, reason: &str) {
    let status = app.exit();
    let log = app.log();
    assert!(status.success(), "{status}; log:\n{log}");
    assert!(
        log.contains(&format!("shutting down reason={reason}")),
        "{log}"
    );
    assert!(
        log.contains("step=instance lock") || !log.contains("a shutdown step failed"),
        "{log}"
    );
    assert!(log.contains("Bounty Board exited code=0"), "{log}");
    let lock = OpenOptions::new()
        .append(true)
        .read(true)
        .open(app.home.path().join("instance.lock"));
    lock.expect("the lock file")
        .try_lock()
        .expect("the lock is free");
    assert!(
        !app.home.path().join("instance.port").exists(),
        "the port file is gone"
    );
}

#[test]
fn lifecycle_closing_the_window_quits_and_runs_the_shutdown() {
    let mut app = start(&[], &[]);
    let window = app.window();
    post(window, WM_CLOSE);
    assert_clean_exit(&mut app, "the application was told to quit");
    assert!(
        app.log()
            .contains("Bounty Board is quitting reason=the window was closed"),
        "{}",
        app.log()
    );
}

#[test]
fn lifecycle_the_end_of_the_session_runs_the_shutdown_before_answering() {
    let mut app = start(&[], &[]);
    let window = app.window();
    assert_eq!(
        send(window, WM_QUERYENDSESSION, 0),
        1,
        "the session may end"
    );
    send(window, WM_ENDSESSION, 1);
    // Windows ends the process once that is answered: the steps must already be done.
    assert!(
        app.log().contains("shutting down reason=the session ended"),
        "{}",
        app.log()
    );
    assert_clean_exit(&mut app, "the session ended");
}

#[test]
fn lifecycle_a_second_launch_shows_the_first_window_and_ends() {
    let mut app = start(&[], &[]);
    let window = app.window();
    app.wait_for_log("==== Bounty Board");
    let mut second = driver::start_in(app.home.path(), &[], &[]);
    let status = driver::wait_exit(&mut second, &app.home);
    assert!(status.success(), "{status}");
    app.wait_for_log("second launch: showing the window");
    post(window, WM_CLOSE);
    assert_clean_exit(&mut app, "the application was told to quit");
}

#[test]
fn entry_point_a_log_level_that_names_none_falls_back_to_info_and_says_so() {
    let mut app = start(&[], &[("LOG_LEVEL", "verbose")]);
    let window = app.window();
    app.wait_for_log("LOG_LEVEL=VERBOSE names no log level; using INFO");
    post(window, WM_CLOSE);
    assert_clean_exit(&mut app, "the application was told to quit");
}

#[test]
fn entry_point_a_log_level_from_the_environment_is_taken_in_any_case() {
    let mut app = start(&[], &[("LOG_LEVEL", " debug ")]);
    let window = app.window();
    app.wait_for_log("log level DEBUG (from LOG_LEVEL)");
    post(window, WM_CLOSE);
    assert_clean_exit(&mut app, "the application was told to quit");
    assert!(app.log().contains("[DEBUG   ]"), "debug lines are written");
}

#[test]
fn entry_point_the_version_is_answered_without_a_window_or_a_log() {
    let home = driver::scratch();
    let output = driver::command()
        .arg("--version")
        .env("BOUNTY_BOARD_HOME", home.path())
        .output()
        .expect("it runs");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("Bounty Board {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(
        !home.path().join(driver::MAIN_LOG).exists(),
        "asking for the version leaves no trace"
    );
}

#[test]
fn entry_point_an_unknown_option_is_refused_with_code_1() {
    let mut app = start(&["--no-such-option"], &[]);
    let status = app.exit();
    assert_eq!(status.code(), Some(1));
    assert!(app.log().contains("Unknown option"), "{}", app.log());
}
