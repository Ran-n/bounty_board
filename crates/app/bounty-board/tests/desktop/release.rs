/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 17:39:03.544042
+ Revised: 	2026/12/22 03:11:15.416826
*/

//! A person's run of the release build: the program a person downloads, started without `--test-driver` on a scratch
//! data folder and profile, every proxy variable pointing at 127.0.0.1:9 ([`Launch::person`]), so no request leaves
//! this PC. With no licence it shows the licence screen, in sight (it is not cloaked: only a driven run is), and each
//! way out quits it through the shutdown steps with no error in its log: its only warnings are requests the dead
//! proxy refused (the update check, as Python warns of one that fails).
//!
//! Opt-in: the window shows, and the build is the one `bounty-board-package build` makes, named in
//! `BOUNTY_BOARD_RELEASE_TEST_BINARY`; run alone:
//!
//! `cargo test -p bounty-board --test desktop -- --ignored --test-threads=1 release::`
//!
//! Each run is on its own scratch PC ([`ScratchPc`]): its registry, its credential service and its AppUserModelID are
//! the scratch PC's, deleted when the test ends, so the user's own are never written. The start-at-logon entry is only
//! read: a scratch settings file doesn't ask for one, and the scratch registry holds none.

use bounty_board_core::SCRATCH_SERVICE_PREFIX;
use bounty_board_ui_shared::harness::{App, Launch, Seen, TrayEntry, scratch};
use bounty_board_windows::ScratchPc;
use windows_sys::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};

/// The variable naming the release build.
const BINARY_ENV: &str = "BOUNTY_BOARD_RELEASE_TEST_BINARY";
/// The line the window writes once it is open, unlicensed and in sight.
const LICENCE_SCREEN: &str = "window ready hidden=false licensed=false";
/// The shutdown's last step's line, and the start's last line.
const SHUT_DOWN: [&str; 2] = ["resources released", "Bounty Board stopped after "];

/// A person's run of the release build, its profile in `profile`.
fn release(pc: &ScratchPc, profile: &tempfile::TempDir) -> Launch {
    let binary = std::env::var_os(BINARY_ENV)
        .unwrap_or_else(|| panic!("{BINARY_ENV} names the release build"));
    Launch::person(binary, pc.run())
        .environment("LOCALAPPDATA", profile.path())
        .environment("APPDATA", profile.path())
}

/// The release build started as a person starts it, once its licence screen is in sight.
fn on_the_licence_screen(launch: Launch) -> App {
    let app = App::start(launch);
    app.wait_for_log(LICENCE_SCREEN);
    app.window();
    app.wait_until(Seen::Shown);
    app
}

/// Wait for `app` to end on its own, and check it ended well, through every shutdown step, with no error said ([`only_the_network_failed`]).
fn ended_cleanly(mut app: App) {
    let status = app.exit();
    let log = app.log();
    assert!(status.success(), "{status}; {log}");
    own_places_only(&log);
    assert!(SHUT_DOWN.iter().all(|line| log.contains(line)), "{log}");
    assert!(
        log.contains("==== Bounty Board") && !log.contains("--test-driver"),
        "{log}"
    );
    only_the_network_failed(&app.errors(), &log);
}

#[test]
#[ignore = "release: shows the window of the build in BOUNTY_BOARD_RELEASE_TEST_BINARY; run alone"]
fn release_a_persons_run_shows_the_licence_screen_and_its_cross_quits() {
    let (pc, profile) = (ScratchPc::new(), scratch());
    let app = on_the_licence_screen(release(&pc, &profile));
    app.post_close();
    ended_cleanly(app);
}

#[test]
#[ignore = "release: shows the window of the build in BOUNTY_BOARD_RELEASE_TEST_BINARY; run alone"]
fn release_a_persons_run_quits_from_the_tray() {
    let (pc, profile) = (ScratchPc::new(), scratch());
    let app = on_the_licence_screen(release(&pc, &profile));
    app.tray().choose(TrayEntry::Quit);
    ended_cleanly(app);
}

#[test]
#[ignore = "release: shows the window of the build in BOUNTY_BOARD_RELEASE_TEST_BINARY; run alone"]
fn release_a_persons_run_quits_when_the_session_ends() {
    let (pc, profile) = (ScratchPc::new(), scratch());
    let app = on_the_licence_screen(release(&pc, &profile));
    assert_eq!(app.send(WM_QUERYENDSESSION, 0), 1, "the session may end");
    app.send(WM_ENDSESSION, 1);
    ended_cleanly(app);
}

#[test]
#[ignore = "release: shows the window of the build in BOUNTY_BOARD_RELEASE_TEST_BINARY; run alone"]
fn release_a_second_person_run_hands_over_and_the_first_still_quits() {
    let (pc, profile) = (ScratchPc::new(), scratch());
    let app = on_the_licence_screen(release(&pc, &profile));
    let second = app.second_launch(release(&pc, &profile));
    assert!(second.success(), "{second}");
    app.wait_for_log("second launch: showing the window");
    assert!(
        app.log().contains("another instance is already running"),
        "{}",
        app.log()
    );
    app.post_close();
    ended_cleanly(app);
}

#[test]
#[ignore = "release: shows the window of the build in BOUNTY_BOARD_RELEASE_TEST_BINARY; run alone"]
fn release_a_persons_run_started_for_the_tray_shows_the_licence_screen() {
    let (pc, profile) = (ScratchPc::new(), scratch());
    let app = on_the_licence_screen(release(&pc, &profile).argument("--minimized"));
    assert!(
        app.log()
            .contains("started for the tray, but not licensed: showing the licence screen"),
        "{}",
        app.log()
    );
    app.post_close();
    ended_cleanly(app);
}

/// The log of warnings and errors `errors` holds nothing but requests the proxy refused, each a warning, as Python logs
/// an update check that couldn't reach the forges: no error, no panic. `log` is the whole log, said when it fails.
pub(super) fn only_the_network_failed(errors: &str, log: &str) {
    for line in errors.lines() {
        assert!(
            line.contains("[WARNING ] ") && line.contains("Io: connection refused"),
            "only a request that could not leave this PC may be a warning: {line}\nthe log:\n{log}"
        );
    }
}

/// The run named its own places, the scratch PC's, and never the user's: a lost switch fails here, not later.
pub(super) fn own_places_only(log: &str) {
    assert!(
        log.contains(&format!("credential service {SCRATCH_SERVICE_PREFIX}"))
            && !log.contains("credential service bounty_board,"),
        "the run named places other than its scratch PC's: {log}"
    );
}
