/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:29.835837
+ Revised: 	2026/12/22 18:56:16.700502
*/

//! Installing the new version from the header: the download with its progress and Cancel beside it, the restart that
//! installs it, and a download that fails or is stopped by quitting.

use super::{INSTALLABLE, OUT, again_on, downloads, offered, on, section};
use crate::assert_every_look;
use bounty_board::demo::{
    outside::asked,
    pc::{FINISH_DOWNLOAD, INSTALLED},
    web::NEW_VERSION,
};
use bounty_board_ui_shared::harness::{App, ERRORS_LOG, MAIN_LOG, State};
use bounty_board_update::names::EXECUTABLE;

const DAMAGED: &str = "new-version,damaged-download";
const TOLD: &str = "Couldn't install version 99.0.0: the download is damaged";

/// Whether the header's notice only tells how far the download is, and can't be clicked.
fn busy(state: &State) -> bool {
    state.page()["header"]["update_busy"] == true
}

/// Install clicked in the header, and the download held halfway.
fn downloading(app: &App) {
    app.click("update-notice");
    app.wait_for("the download", |state| {
        offered(state) == "Downloading… 50%" && busy(state)
    });
    app.wait_for_log("update 99.0.0: downloading");
}

/// The download let go on, and the build proven.
fn ready(app: &App) {
    std::fs::write(app.home().join(FINISH_DOWNLOAD), "").expect("the download let go on");
    app.wait_for("ready", |state| {
        offered(state) == "Restart to update" && !busy(state)
    });
    app.wait_for_log("update 99.0.0: ready");
}

#[test]
fn test_the_header_offers_install() {
    let app = on(INSTALLABLE);
    assert_eq!(offered(&app.state()), "Install 99.0.0");
    assert_every_look(&app, "updates/install");
    app.close();
}

#[test]
fn test_the_header_offers_install_and_starts_it() {
    let app = on(INSTALLABLE);
    assert_eq!(offered(&app.state()), "Install 99.0.0");
    downloading(&app);
    assert_ne!(
        app.state().page()["tab"],
        "settings",
        "the header installs where it is"
    );
    ready(&app);
    app.close();
}

#[test]
fn test_install_downloads_with_progress_then_offers_restart() {
    let app = on(INSTALLABLE);
    downloading(&app);
    assert_every_look(&app, "updates/downloading");
    ready(&app);
    let kept = app
        .home()
        .join("updates")
        .join("99.0.0")
        .join("bounty-board.exe");
    assert!(kept.exists(), "the build kept in the data folder");
    assert_every_look(&app, "updates/ready");
    app.close();
}

/// Restart to update starts the installer on the build downloaded, and the app quits the clean way.
fn restart(mut app: App) {
    downloading(&app);
    ready(&app);
    app.click("update-notice");
    let status = app.exit();
    assert!(status.success(), "{status}");
    let started: Vec<_> = asked(app.home())
        .into_iter()
        .filter(|(port, _)| port == "update install")
        .collect();
    assert_eq!(started.len(), 1, "{started:?}");
    // The helper is handed the build this run downloaded and checked (one program, where Python's was a folder), and
    // the folder the app is installed in.
    let helper = &started[0].1;
    assert_eq!(helper["from"], "1.0.0");
    assert_eq!(
        helper["prepared"],
        format!("updates/{NEW_VERSION}/{EXECUTABLE}")
    );
    assert_eq!(helper["target"], INSTALLED);
    let log = app.log();
    for step in [
        "restarting to update to 99.0.0",
        "quit requested",
        "scheduler stopped",
        "Bounty Board exited code=0",
    ] {
        assert!(log.contains(step), "missing from the log: {step}\n{log}");
    }
    assert!(
        log.contains("Bounty Board is quitting reason=restarting to update"),
        "the tray's way out: {log}"
    );
    assert_eq!(app.errors(), "");
}

#[test]
fn test_the_header_restarts_when_ready() {
    restart(on(INSTALLABLE));
}

#[test]
fn test_restart_to_update_starts_the_helper_and_quits_cleanly() {
    restart(on(INSTALLABLE));
}

/// Cancel beside the notice (a real click): the held download stops, nothing it saved is kept, and Install is offered
/// again with nothing said as a failure.
#[test]
fn test_cancel_beside_the_notice_stops_the_download_and_offers_install_again() {
    let app = on(INSTALLABLE);
    downloading(&app);
    assert!(app.state().visible("update-cancel").is_some());
    app.click("update-cancel");
    // Cancel goes with the download, in the frame drawn after it.
    let state = app.wait_for("Install again, Cancel gone", |state| {
        offered(state) == "Install 99.0.0" && !busy(state) && state.whole("update-cancel").is_none()
    });
    app.wait_for_log("preparing version 99.0.0 was cancelled");
    assert!(
        !app.home()
            .join("updates")
            .join("99.0.0")
            .join(EXECUTABLE)
            .exists()
    );
    assert!(state.messages().is_empty(), "{:?}", state.messages());
    app.close();
}

#[test]
fn test_the_next_start_offers_restart_without_downloading_again() {
    let app = on(INSTALLABLE);
    downloading(&app);
    ready(&app);
    let before = downloads(&app);
    let app = again_on(app, INSTALLABLE);
    app.wait_for("ready again", |state| offered(state) == "Restart to update");
    app.wait_for_log("version 99.0.0 was prepared by an earlier run");
    assert_eq!(downloads(&app), before, "not downloaded again");
    app.close();
}

/// The damaged download refused, and the notice back to what it says of the version.
pub(super) fn failed() -> App {
    let app = on(DAMAGED);
    std::fs::write(app.home().join(FINISH_DOWNLOAD), "").expect("nothing to hold for");
    app.click("update-notice");
    app.wait_for("the failure told", |state| {
        state
            .messages()
            .iter()
            .any(|(_, text)| text.starts_with(TOLD))
    });
    app.wait_for("the notice again", |state| offered(state) == OUT);
    app
}

#[test]
fn test_after_a_failed_install_the_header_opens_settings_to_say_why() {
    let app = failed();
    app.click("update-notice");
    let state = app.wait_for("Settings at Updates", |state| {
        state.page()["tab"] == "settings"
    });
    let install = &section(&state)["install"];
    assert!(
        install[0]
            .as_str()
            .is_some_and(|said| said.contains("damaged")),
        "{install}"
    );
    app.close();
}

#[test]
fn test_a_failed_install_is_told_once_however_often_the_window_redraws() {
    let app = failed();
    for tab in ["events", "regionals", "settings", "regionals"] {
        app.click(&format!("tab-{tab}"));
        app.wait_for(tab, |state| state.page()["tab"] == tab);
    }
    let state = app.state();
    let told: Vec<_> = state
        .messages()
        .into_iter()
        .filter(|(_, text)| text.starts_with(TOLD))
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(
        app.log().matches("preparing version 99.0.0 failed").count(),
        1
    );
    app.close();
}

#[test]
fn test_a_download_stopped_by_quitting_is_not_told() {
    let app = on(INSTALLABLE);
    downloading(&app);
    let home = app.close_and_keep();
    let read = |name: &str| std::fs::read_to_string(home.path().join(name)).unwrap_or_default();
    let log = read(MAIN_LOG);
    assert!(log.contains("Bounty Board exited code=0"), "{log}");
    assert!(!log.contains("Couldn't install"), "{log}");
    assert_eq!(read(ERRORS_LOG), "", "a stop asked for is no failure");
}

/// Restart to update asks the window to quit as the tray's Quit does: on the window's own loop, through the quit
/// requests, so what the window remembers is saved and every shutdown step runs once.
#[test]
fn test_restart_to_update_quits_the_way_the_tray_does() {
    let mut app = on(INSTALLABLE);
    downloading(&app);
    ready(&app);
    app.click("update-notice");
    assert!(app.exit().success());
    let log = app.log();
    let asked = log
        .find("Bounty Board is quitting reason=restarting to update")
        .expect(&log);
    let quit = log.find("quit requested").expect(&log);
    let steps = log.find("shutting down").expect(&log);
    assert!(asked < quit && quit < steps, "{log}");
    assert_eq!(log.matches("shutting down").count(), 1);
}
