/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:39:27.721968
+ Revised: 	2026/12/27 12:16:06.170146
*/

//! The shutdown of the real composition: every step in Python's order, once, each even when one before it failed.

use super::{WAIT, built_on, held, nowhere, scratch, steps_run};
use crate::composition::{self, Halt};
use bounty_board_core::log_capture::logs_at;
use bounty_board_official_site::Browser;
use std::sync::Arc;

#[test]
fn test_close_releases_everything_and_can_run_twice() {
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &nowhere());
    let shutdown = held(&built.services);
    let ((), log) = logs_at(tracing::Level::DEBUG, || {
        shutdown.run("the test", WAIT);
        shutdown.run("the test again", WAIT);
        composition::close(&built.services);
    });
    assert!(shutdown.finished());
    let expected = [
        "saves under way",
        "sign-in window",
        "page window",
        "read retries",
        "update checks",
        "scheduler",
        "auto entries",
        "licence checks",
        "update download",
        "settings",
    ];
    assert_eq!(steps_run(&log), [expected, expected].concat(), "{log}");
    assert_eq!(log.matches("shutting down").count(), 1, "{log}");
    assert_eq!(log.matches("resources released").count(), 2, "{log}");
    assert!(!log.contains("failed"), "{log}");
    assert!(built.client.stopper().is_stopped());
    let refused = built.window.read("https://tickets.test/regional");
    assert!(refused.expect_err("closed").0.contains("closing"));
}

/// Retry waits ignored the shutdown, so lookup threads overran the scheduler's stop timeout.
#[test]
fn regression_close_stops_the_read_retries_and_build_allows_them_again() {
    let (_scratch, folder) = scratch();
    let first = built_on(&folder, &nowhere());
    assert!(!first.client.stopper().is_stopped());
    held(&first.services).run("the test", WAIT);
    assert!(first.client.stopper().is_stopped());
    drop(first);
    let again = built_on(&folder, &nowhere());
    assert!(!again.client.stopper().is_stopped());
    held(&again.services).run("the test", WAIT);
}

/// A window that failed while closing left the HTTP client and the database open.
#[test]
fn regression_a_step_that_fails_to_close_leaves_the_others_releasing() {
    let (_scratch, folder) = scratch();
    let mut built = built_on(&folder, &nowhere());
    built.services.halts[0] = Halt {
        name: "page window",
        run: Arc::new(|| panic!("stuck")),
    };
    built
        .services
        .settings
        .update(&mut |settings| settings.theme = "nord".to_owned())
        .expect("saved");
    let shutdown = held(&built.services);
    let ((), log) = logs_at(tracing::Level::DEBUG, || shutdown.run("the test", WAIT));
    assert!(
        log.contains("closing the page window failed") && log.contains("stuck"),
        "{log}"
    );
    assert!(
        log.contains("resources released, 1 step(s) failed"),
        "{log}"
    );
    let after = steps_run(&log);
    assert_eq!(after.first().map(String::as_str), Some("saves under way"));
    assert!(after.contains(&"settings".to_owned()) && !after.contains(&"page window".to_owned()));
    assert!(
        built.client.stopper().is_stopped(),
        "the steps after it ran"
    );
    let written =
        std::fs::read_to_string(folder.settings()).expect("the settings were written out");
    assert!(written.contains("\"nord\""), "{written}");
}

#[test]
fn test_close_stops_the_licence_checks() {
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &nowhere());
    let checks = &built.services.licence_checks;
    checks.start().expect("started");
    assert!(!checks.stop_signal().is_set());
    held(&built.services).run("the test", WAIT);
    assert!(checks.stop_signal().is_set());
}

/// The Rust client has no close of its own: its connections end with the last of its clones, after every step. What
/// streams through it, the download, is stopped by a step, before the settings are written out last.
#[test]
fn test_closing_stops_an_update_download_before_the_http_client() {
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &nowhere());
    let shutdown = held(&built.services);
    let ((), log) = logs_at(tracing::Level::DEBUG, || shutdown.run("the test", WAIT));
    let steps = steps_run(&log);
    let at = |name: &str| steps.iter().position(|step| step == name);
    assert!(
        at("update download").is_some_and(|download| Some(download + 1) == at("settings")),
        "{steps:?}"
    );
    assert_eq!(steps.last().map(String::as_str), Some("settings"));
}

/// Used to be: settings were written on the caller's thread, so nothing was ever pending at shutdown. Now a change
/// may still be queued for the writer when the app quits; the shutdown writes it out.
#[test]
fn regression_close_writes_out_the_settings_changed_last() {
    let (_scratch, folder) = scratch();
    let built = built_on(&folder, &nowhere());
    built
        .services
        .settings
        .update(&mut |settings| settings.theme = "nord".to_owned())
        .expect("saved");
    held(&built.services).run("the test", WAIT);
    let text = std::fs::read_to_string(folder.settings()).expect("written out");
    let saved: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(saved["theme"], "nord");
}
