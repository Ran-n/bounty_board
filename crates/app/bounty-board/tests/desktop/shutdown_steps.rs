/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:01:05.114830
+ Revised: 	2026/12/27 12:16:07.459745
*/

//! Every shutdown step runs, once, on every way the window can be quit (docs/architecture.md, "Threads and shutdown";
//! docs/parity.md): the cross, the end of the session, the tray's Quit and Restart to update. Each step says it is done
//! at the debug level only, so these runs log at DEBUG. Ctrl+C and the console's events are `console.rs`'s, since the
//! app under test has no console; the page window's and the read retries' steps are a person's run's
//! (`composition::real`), whose quits `release.rs` runs on the release build.

use super::app;
use bounty_board::demo::{TWISTS_ENV, pc::FINISH_DOWNLOAD};
use bounty_board_ui_shared::harness::{App, Launch, TrayEntry};

/// The steps the shutdown runs, in their order, as they are named in the log.
const STEPS: [&str; 3] = ["services", "instance lock", "running mark"];
/// What the "services" step lets go of, in its order (`composition::running::close`).
const RELEASES: [&str; 8] = [
    "saves under way",
    "sign-in window",
    "update checks",
    "scheduler",
    "auto entries",
    "licence checks",
    "update download",
    "settings",
];

fn logging_every_step(launch: Launch) -> Launch {
    launch.environment("LOG_LEVEL", "DEBUG")
}

/// The position in `log` of the line saying `what` was done for `name` (`done step=instance lock`), which it says once.
fn said(log: &str, what: &str, name: &str) -> usize {
    let line = format!("{what} step={name}");
    let ends_a_line = |(at, _): &(usize, &str)| log[at + line.len()..].starts_with(['\r', '\n']);
    let lines: Vec<usize> = log
        .match_indices(&line)
        .filter(ends_a_line)
        .map(|(at, _)| at)
        .collect();
    match lines[..] {
        [at] => at,
        [] => panic!("no {what} for the {name} step:\n{log}"),
        _ => panic!("{what} {} times for the {name} step:\n{log}", lines.len()),
    }
}

/// The run ended with code 0 after `reason`'s shutdown, every step and release said once and in order, nothing failed.
fn every_step_ran(app: &mut App, reason: &str, steps: &[&str]) {
    let status = app.exit();
    let log = app.log();
    assert!(status.success(), "{status}; log:\n{log}");
    assert_eq!(log.matches("shutting down reason=").count(), 1, "{log}");
    assert!(
        log.contains(&format!("shutting down reason={reason}")),
        "{log}"
    );
    let mut last = log
        .find("shutting down reason=")
        .expect("the shutdown began");
    for step in steps {
        let at = said(&log, "done", step);
        assert!(at > last, "{step} out of order:\n{log}");
        last = at;
    }
    let mut last = 0;
    for release in RELEASES {
        let at = said(&log, "released", release);
        assert!(at > last, "{release} out of order:\n{log}");
        last = at;
    }
    assert!(
        !log.contains("failed step=") && !log.contains("a shutdown step"),
        "{log}"
    );
    assert!(log.contains("Bounty Board exited code=0"), "{log}");
}

#[test]
fn lifecycle_closing_the_window_runs_every_shutdown_step() {
    let mut app = App::drawn(logging_every_step(app()));
    app.post_close();
    every_step_ran(&mut app, "the application was told to quit", &STEPS);
}

#[test]
fn lifecycle_the_end_of_the_session_runs_every_shutdown_step() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};
    let mut app = App::drawn(logging_every_step(app()));
    assert_eq!(app.send(WM_QUERYENDSESSION, 0), 1, "the session may end");
    app.send(WM_ENDSESSION, 1);
    every_step_ran(&mut app, "the session ended", &STEPS);
}

#[test]
fn lifecycle_quit_in_the_tray_runs_every_shutdown_step_the_tray_first() {
    let launch = logging_every_step(app()).environment(TWISTS_ENV, "tray");
    let mut app = App::drawn(launch);
    app.tray().choose(TrayEntry::Quit);
    let steps = ["tray", "services", "instance lock", "running mark"];
    every_step_ran(&mut app, "the application was told to quit", &steps);
}

#[test]
fn lifecycle_restart_to_update_runs_every_shutdown_step() {
    let launch = logging_every_step(app()).environment(TWISTS_ENV, "new-version");
    let mut app = App::drawn(launch);
    app.click("update-notice");
    app.wait_for_log("update 99.0.0: downloading");
    std::fs::write(app.home().join(FINISH_DOWNLOAD), "").expect("the download let go on");
    app.wait_for("ready", |state| {
        state.page()["header"]["update"] == "Restart to update"
    });
    app.click("update-notice");
    every_step_ran(&mut app, "the application was told to quit", &STEPS);
}
