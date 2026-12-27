/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.642740
+ Revised: 	2026/12/27 12:16:06.979118
*/

//! The entry points (`tests/test_main.py`): the start-up order and clean-up of the app, the web windows' starts, the
//! uptime line, on a [`World`] that writes down each step.

mod catch_up;
mod newer;
mod person;
mod pieces;
mod told;
mod world;

use super::{Handed, program, uptime};
use crate::{failure::Failure, options::Entry};
use bounty_board_core::log_capture::logs_at;
use std::time::{Duration, Instant};
use world::{Recorder, Twist};

/// What a whole start does, the window included: what [`super::hold_in_order`] holds and [`crate::composition::start`]
/// starts in the app's own order (Python's `STARTED`).
const STARTED: [&str; 15] = [
    "logging",
    "crash hooks",
    "header",
    "lock",
    "mark",
    "listen",
    "build",
    "settle",
    "tray",
    "sync logon",
    "update watch start",
    "scheduler start",
    "auto entries start",
    "licence checks start",
    "window",
];
/// The shutdown steps [`super::hold_in_order`] adds, in the order they run: the tray, what works behind the window,
/// the instance lock, the installer's mark.
const STOPPED: [&str; 4] = ["tray stop", "close", "release", "mark release"];

fn app(recorder: &mut Recorder) -> u8 {
    let entry = Ok(Entry::App(crate::options::Options::default()));
    program(entry, &Handed::nothing(Instant::now()), recorder)
}

fn whole() -> Vec<&'static str> {
    STARTED.iter().chain(&STOPPED).copied().collect()
}

#[test]
fn test_uptime() {
    let cases = [
        (400, "0 s"),
        (38_900, "38 s"),
        (60_000, "1 min"),
        ((14 * 60 + 5) * 1000, "14 min"),
        ((2 * 3600 + 14 * 60 + 59) * 1000, "2 h 14 min"),
    ];
    for (millis, text) in cases {
        assert_eq!(uptime(Duration::from_millis(millis)), text);
    }
}

#[test]
fn test_run_logs_first_then_starts_everything_and_cleans_up() {
    let mut recorder = Recorder::new(&[]);
    let (code, log) = logs_at(tracing::Level::INFO, || app(&mut recorder));
    assert_eq!(code, 0);
    assert_eq!(recorder.calls(), whole());
    assert!(
        log.contains("Bounty Board started") && log.contains("Bounty Board stopped after 0 s"),
        "{log}"
    );
}

#[test]
fn test_a_second_start_shows_the_first_window_and_stops() {
    let mut recorder = Recorder::new(&[Twist::SecondCopy]);
    assert_eq!(app(&mut recorder), 0);
    assert_eq!(
        recorder.calls(),
        ["logging", "crash hooks", "header", "lock", "show existing"]
    );
}

#[test]
fn regression_a_data_folder_that_cannot_be_used_is_said_and_nothing_starts() {
    // Creating the log folder failed before any logging existed: the app ended without a word.
    let mut recorder = Recorder::new(&[Twist::NoDataFolder]);
    assert_eq!(app(&mut recorder), 1);
    assert_eq!(recorder.calls(), Vec::<&str>::new());
    let told = recorder.told();
    assert!(
        matches!(&told[..], [Failure { reason, .. }] if reason.contains("can't start: its data folder can't be used") && reason.contains("Access is denied")),
        "{told:?}"
    );
}

#[test]
fn test_ctrl_c_still_cleans_up() {
    let mut recorder = Recorder::new(&[Twist::QuitInWindow("Ctrl+C")]);
    let (code, log) = logs_at(tracing::Level::INFO, || app(&mut recorder));
    assert_eq!(code, 0);
    assert_eq!(recorder.calls()[STARTED.len()..], STOPPED);
    assert!(
        log.contains("shutting down reason=\"Ctrl+C\"") || log.contains("reason=Ctrl+C"),
        "{log}"
    );
    assert!(log.contains("stopped after"), "{log}");
}

/// A panic in the window: the shutdown steps still run, as for "a fatal error", and the panic goes on (the crash hook
/// logs it, `crash_hooks::tests`).
#[test]
fn test_a_fatal_error_is_logged_cleaned_up_and_raised() {
    let mut recorder = Recorder::new(&[Twist::WindowPanics]);
    let (raised, log) = logs_at(tracing::Level::INFO, || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app(&mut recorder)))
    });
    assert!(raised.is_err(), "raised");
    let calls = recorder.calls();
    assert_eq!(calls[calls.len() - STOPPED.len()..], STOPPED);
    assert!(log.contains("a fatal error"), "{log}");
}

#[test]
fn regression_a_logon_entry_the_registry_refuses_is_logged_and_the_app_still_starts() {
    // A policy on the Run key made the sync raise: a fatal error, no window and no tray.
    let mut recorder = Recorder::new(&[Twist::LogonRefused]);
    let (code, log) = logs_at(tracing::Level::ERROR, || app(&mut recorder));
    assert_eq!(code, 0);
    assert_eq!(
        recorder.calls(),
        whole(),
        "the rest still starts, the window too"
    );
    assert!(
        log.contains("the start-at-logon entry could not be brought in line with the setting")
            && log.contains("Access is denied"),
        "{log}"
    );
    assert!(recorder.told().is_empty());
}

/// A bug before the window opens: said in the box (the app would seem to do nothing), the lock and the mark let go,
/// the shutdown steps run for "a fatal error", and the panic goes on.
#[test]
fn regression_a_bug_before_the_window_is_told_released_and_raised() {
    for (twist, said) in [
        (Twist::BuildPanics, "a bug while building"),
        (Twist::StartPanics, "a bug while starting"),
    ] {
        let mut recorder = Recorder::new(&[twist]);
        let (raised, log) = logs_at(tracing::Level::INFO, || {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app(&mut recorder)))
        });
        assert!(raised.is_err(), "{twist:?} raised");
        let told = recorder.told();
        assert_eq!(
            told,
            [Failure::start(format!(
                "Bounty Board couldn't start: {said}"
            ))],
            "{twist:?}"
        );
        let calls = recorder.calls();
        assert!(!calls.contains(&"window"), "{calls:?}");
        assert!(log.contains("a fatal error"), "{log}");
        assert!(log.contains("Bounty Board stopped after"), "{log}");
        if twist == Twist::BuildPanics {
            assert_eq!(calls.last(), Some(&"release"), "{calls:?}");
        } else {
            assert_eq!(calls[calls.len() - STOPPED.len()..], STOPPED, "{calls:?}");
        }
    }
}

#[test]
fn test_a_failure_once_the_window_exists_shows_no_box() {
    let mut recorder = Recorder::new(&[Twist::WindowPanics]);
    let raised = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app(&mut recorder)));
    assert!(raised.is_err());
    assert!(recorder.told().is_empty(), "nothing is told: no box");
}

#[test]
fn test_a_failed_start_releases_the_lock_without_a_tray() {
    let mut recorder = Recorder::new(&[Twist::BuildFails]);
    assert_eq!(app(&mut recorder), 1);
    let calls = recorder.calls();
    assert_eq!(calls.last(), Some(&"release"));
    assert!(
        !calls.contains(&"tray stop") && !calls.contains(&"tray"),
        "{calls:?}"
    );
    assert_eq!(recorder.told(), [Failure::start("database is locked")]);
}

#[test]
fn regression_a_stop_signal_while_the_services_are_built_finds_no_window_and_stops_like_ctrl_c() {
    // The handlers were set only after the build: a stop during a database upgrade ended the process on the spot,
    // the lock and the installer's mark still held.
    let mut recorder = Recorder::new(&[Twist::QuitWhileBuilding]);
    let (code, log) = logs_at(tracing::Level::INFO, || app(&mut recorder));
    assert_eq!(code, 0);
    let calls = recorder.calls();
    assert_eq!(calls[calls.len() - 2..], ["build", "release"], "{calls:?}");
    assert!(
        calls.contains(&"mark") && !calls.contains(&"window"),
        "{calls:?}"
    );
    assert!(
        log.contains("Ctrl+Break before the window opened: quitting"),
        "{log}"
    );
}

#[test]
fn regression_a_stop_signal_before_the_window_exists_stops_like_ctrl_c() {
    // The quit was posted to a window that didn't exist yet and silently skipped: the signal did nothing.
    let mut recorder = Recorder::new(&[Twist::QuitWhileListening]);
    assert_eq!(app(&mut recorder), 0);
    let calls = recorder.calls();
    assert!(
        !calls.contains(&"window") && calls.last() == Some(&"release"),
        "{calls:?}"
    );
}

#[test]
fn regression_a_step_that_fails_while_stopping_does_not_skip_the_rest() {
    // A tray that raised on stop left the services open and both locks held.
    let mut recorder = Recorder::new(&[Twist::StuckTray]);
    let (code, log) = logs_at(tracing::Level::INFO, || app(&mut recorder));
    assert_eq!(code, 0);
    assert_eq!(
        recorder.calls()[STARTED.len()..],
        ["close", "release", "mark release"]
    );
    assert!(log.contains("stopping the tray failed"), "{log}");
    assert!(log.contains("tray thread is gone"), "{log}");
}

#[test]
fn regression_the_window_releases_everything_before_it_closes_and_only_once() {
    // The built app ended with its window, before the steps after it: nothing was released.
    let mut recorder = Recorder::new(&[Twist::WindowReleases]);
    assert_eq!(app(&mut recorder), 0);
    let calls = recorder.calls();
    assert_eq!(
        calls[calls.len() - 5..],
        [
            "released by the window",
            "tray stop",
            "close",
            "release",
            "mark release"
        ]
    );
    assert_eq!(calls.iter().filter(|call| **call == "close").count(), 1);
    assert_eq!(calls.iter().filter(|call| **call == "release").count(), 1);
}

#[test]
fn test_the_installers_running_mark_is_held_from_start_to_stop() {
    let mut recorder = Recorder::new(&[]);
    app(&mut recorder);
    let calls = recorder.calls();
    let held = calls.iter().position(|call| *call == "mark");
    assert_eq!(
        held,
        Some(
            calls
                .iter()
                .position(|call| *call == "lock")
                .expect("locked")
                + 1
        )
    );
    assert_eq!(calls.last(), Some(&"mark release"));
}

#[test]
fn test_a_second_launch_never_holds_the_running_mark() {
    let mut recorder = Recorder::new(&[Twist::SecondCopy]);
    app(&mut recorder);
    assert!(!recorder.calls().contains(&"mark") && recorder.calls().contains(&"show existing"));
}

#[test]
fn test_a_second_window_never_holds_the_running_mark() {
    for mode in ["sign-in", "read-page"] {
        let mut recorder = Recorder::new(&[]);
        program(
            Ok(Entry::WebWindow(mode)),
            &Handed::nothing(Instant::now()),
            &mut recorder,
        );
        assert!(!recorder.calls().contains(&"mark") && !recorder.calls().contains(&"lock"));
    }
}

#[test]
fn regression_only_the_app_says_it_exited() {
    // Every web window's process wrote "Bounty Board exited code=0" into page-window.log, as if the app had quit.
    for mode in ["sign-in", "read-page"] {
        let mut recorder = Recorder::new(&[]);
        let start = Handed::nothing(Instant::now());
        let (_, log) = logs_at(tracing::Level::INFO, || {
            program(Ok(Entry::WebWindow(mode)), &start, &mut recorder)
        });
        assert!(!log.contains("Bounty Board exited"), "{mode}: {log}");
    }
    let (_, log) = logs_at(tracing::Level::INFO, || app(&mut Recorder::new(&[])));
    assert!(log.contains("Bounty Board exited code=0"), "{log}");
}

#[test]
fn test_the_sign_in_flag_only_runs_the_sign_in_window() {
    let mut recorder = Recorder::new(&[]);
    let code = program(
        Ok(Entry::WebWindow("sign-in")),
        &Handed::nothing(Instant::now()),
        &mut recorder,
    );
    assert_eq!(code, 0);
    assert_eq!(recorder.calls(), ["sign-in window"]);
}

#[test]
fn test_the_read_page_flag_only_runs_the_page_window() {
    let mut recorder = Recorder::new(&[]);
    let code = program(
        Ok(Entry::WebWindow("read-page")),
        &Handed::nothing(Instant::now()),
        &mut recorder,
    );
    assert_eq!(code, 0);
    assert_eq!(recorder.calls(), ["page window"]);
}

#[test]
fn entry_point_a_wrong_option_is_logged_then_told_and_nothing_starts() {
    let mut recorder = Recorder::new(&[]);
    let code = program(
        Err("Unknown option."),
        &Handed::nothing(Instant::now()),
        &mut recorder,
    );
    assert_eq!(code, 1);
    assert_eq!(recorder.calls(), ["logging", "crash hooks", "header"]);
    assert_eq!(recorder.told(), [Failure::start("Unknown option.")]);
}

#[test]
fn entry_point_after_an_update_the_old_copy_is_waited_for_before_the_lock() {
    let mut recorder = Recorder::new(&[]);
    let handed = Handed {
        wait_pid: Some(4242),
        ..Handed::nothing(Instant::now())
    };
    program(
        Ok(Entry::App(crate::options::Options::default())),
        &handed,
        &mut recorder,
    );
    let calls = recorder.calls();
    assert_eq!(calls[3..5], ["wait for the old copy", "lock"], "{calls:?}");
    assert_eq!(recorder.waited(), [4242]);
}

#[test]
fn entry_point_the_update_helper_replaces_the_program_and_nothing_else() {
    let mut recorder = Recorder::new(&[]);
    let arguments = vec!["download".into()];
    let (code, log) = logs_at(tracing::Level::INFO, || {
        let entry = Ok(Entry::Replace(arguments));
        program(entry, &Handed::nothing(Instant::now()), &mut recorder)
    });
    assert_eq!(code, 1, "the helper's own code");
    assert_eq!(recorder.calls(), ["replace"], "no log, lock or window");
    assert!(!log.contains("exited"), "{log}");
}

#[test]
fn entry_point_what_opens_the_app_after_a_setup_takes_no_lock() {
    let mut recorder = Recorder::new(&[]);
    let entry = Ok(Entry::Reopen(vec!["app".into(), "log".into()]));
    let code = program(entry, &Handed::nothing(Instant::now()), &mut recorder);
    assert_eq!((code, recorder.calls()), (2, vec!["reopen"]));
}
