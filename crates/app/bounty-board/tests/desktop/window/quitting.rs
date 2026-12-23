/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:30.068762
+ Revised: 	2026/12/22 12:30:55.082871
*/

//! Every way out: the window's cross, the tray's Quit, hiding to the tray and back, and what each saves first; a save or a
//! shutdown step that fails stops none of them.

use super::{typed_in_the_search, with_tray};
use crate::{app, saved, tray::assert_quit_cleanly};
use bounty_board::{
    demo::{TWISTS_ENV, saves::REFUSE_SAVES},
    logging::LEVEL_ENV,
};
use bounty_board_ui_shared::harness::{App, Seen, TrayEntry};

/// How often the log says `text`.
fn said(app: &App, text: &str) -> usize {
    app.log().matches(text).count()
}

#[test]
fn test_close_quits_by_default_and_saves_state() {
    let mut app = App::drawn(app());
    typed_in_the_search(&app, "porto");
    app.post_close();
    assert!(app.exit().success(), "{}", app.log());
    assert_eq!(saved(app.home())["view"]["regionals"]["query"], "porto");
    assert_eq!(saved(app.home())["close_to_tray"], false);
    assert!(
        app.log()
            .contains("Bounty Board is quitting reason=the window was closed")
    );
}

/// The window's cross quits through the app, which closes the window once: gpui is never left to destroy one Windows
/// had already destroyed, which it logged as two errors on every close.
#[test]
fn regression_closing_the_window_logs_no_error() {
    let mut app = App::drawn(app());
    app.post_close();
    assert!(app.exit().success());
    assert_eq!(app.errors(), "");
    assert!(
        !app.log().contains("Invalid window handle"),
        "{}",
        app.log()
    );
}

#[test]
fn test_close_hides_to_the_tray_when_asked() {
    let mut app = App::drawn(with_tray(""));
    crate::tray::keep_in_tray(&app);
    app.post_close();
    app.wait_until(Seen::Hidden);
    assert!(app.is_running(), "hidden, not quit");
    app.tray().choose(TrayEntry::Quit);
    assert_quit_cleanly(&mut app);
}

#[test]
fn test_closing_to_the_tray_logs_the_close() {
    let mut app = App::drawn(with_tray(""));
    crate::tray::keep_in_tray(&app);
    app.post_close();
    app.wait_for_log("window closed: still running in the tray");
    app.wait_until(Seen::Hidden);
    assert_eq!(said(&app, "quit requested"), 0, "hidden, not quit");
    app.tray().choose(TrayEntry::Quit);
    assert_quit_cleanly(&mut app);
}

/// The cross and the tray's Quit both asked at once: the shutdown runs once.
#[test]
fn test_quit_runs_once() {
    let mut app = App::drawn(with_tray(""));
    app.tray().choose(TrayEntry::Quit);
    app.post_close();
    assert_quit_cleanly(&mut app);
    assert_eq!(said(&app, "shutting down"), 1, "{}", app.log());
    assert_eq!(said(&app, "scheduler stopped"), 1);
}

/// The tray's Open, Check now and Quit reach the window, which acts on each on its own loop.
#[test]
fn test_window_hooks_post_to_the_page_loop() {
    let mut app = App::drawn(with_tray(""));
    app.click("hide-to-tray");
    app.wait_until(Seen::Hidden);
    app.tray().choose(TrayEntry::Open);
    app.wait_until(Seen::Shown);
    app.tray().choose(TrayEntry::CheckNow);
    app.wait_for_log("check requested");
    app.tray().choose(TrayEntry::Quit);
    assert_quit_cleanly(&mut app);
}

#[test]
fn test_hide_saves_state_and_hides_the_window() {
    let app = App::drawn(with_tray(""));
    typed_in_the_search(&app, "vigo");
    app.resize(1300.0, 850.0);
    // what is saved is the whole window, its frame included, as 0.x saved it
    let [left, _, right, _] = crate::shell::place(app.window());
    let whole = f64::from(right - left);
    assert_ne!(
        saved(app.home())["view"]["window"]["width"],
        whole,
        "not saved yet"
    );
    app.click("hide-to-tray");
    app.wait_until(Seen::Hidden);
    app.wait_for("the search and the size saved", |_| {
        let view = &saved(app.home())["view"];
        view["regionals"]["query"] == "vigo" && view["window"]["width"] == whole
    });
    let mut app = app;
    app.tray().choose(TrayEntry::Quit);
    assert_quit_cleanly(&mut app);
}

#[test]
fn test_hide_works_with_close_to_tray_off() {
    let mut app = App::drawn(with_tray(""));
    assert_eq!(saved(app.home())["close_to_tray"], false);
    app.click("hide-to-tray");
    app.wait_until(Seen::Hidden);
    assert!(app.is_running());
    app.wait_for_log("window hidden to the tray");
    app.tray().choose(TrayEntry::Quit);
    assert_quit_cleanly(&mut app);
}

#[test]
fn test_hiding_releases_nothing() {
    let mut app = App::drawn(with_tray(""));
    app.click("hide-to-tray");
    app.wait_until(Seen::Hidden);
    app.wait_for_log("window hidden to the tray");
    let log = app.log();
    assert!(
        !log.contains("shutting down") && !log.contains("scheduler stopped"),
        "{log}"
    );
    assert!(app.is_running());
    app.tray().choose(TrayEntry::Quit);
    assert_quit_cleanly(&mut app);
}

#[test]
fn test_show_after_hide_brings_the_window_back() {
    let app = App::drawn(with_tray(""));
    app.click("hide-to-tray");
    app.wait_until(Seen::Hidden);
    app.tray().choose(TrayEntry::Open);
    app.wait_until(Seen::Shown);
    let before = app.state().frame();
    app.click("tab-events");
    app.wait_for("drawn again", |state| {
        state.frame() > before && state.page()["tab"] == "events"
    });
    app.close();
}

/// Saves refused (`Twist::RefusedSaves`), as `kind` says: a refusal, or a bug.
fn refusing(kind: &str) -> App {
    let app = App::drawn(with_tray(",refused-saves"));
    std::fs::write(app.home().join(REFUSE_SAVES), kind).expect("saves refused from now on");
    app
}

#[test]
fn test_a_failed_save_does_not_block_quitting() {
    let mut app = refusing("refused");
    app.post_close();
    assert!(app.exit().success(), "{}", app.log());
    assert!(
        app.log().contains("could not save the window state"),
        "{}",
        app.log()
    );
}

#[test]
fn test_quitting_always_destroys_the_window_even_if_the_save_raises() {
    for (kind, quit) in [
        ("refused", "close"),
        ("panic", "close"),
        ("refused", "tray"),
        ("panic", "tray"),
    ] {
        let mut app = refusing(kind);
        if quit == "tray" {
            app.tray().choose(TrayEntry::Quit);
        } else {
            app.post_close();
        }
        assert!(app.exit().success(), "{kind}, {quit}: {}", app.log());
        assert!(!app.shown(), "{kind}, {quit}");
        assert!(
            app.errors().contains("could not save the window state"),
            "{kind}, {quit}: {}",
            app.errors()
        );
    }
}

#[test]
fn test_hide_still_hides_when_saving_fails() {
    let mut app = refusing("refused");
    app.click("hide-to-tray");
    app.wait_until(Seen::Hidden);
    assert!(
        app.errors().contains("could not save the window state"),
        "{}",
        app.errors()
    );
    app.tray().choose(TrayEntry::Quit);
    assert!(app.exit().success());
}

#[test]
fn test_hiding_still_hides_when_the_save_raises_a_bug() {
    let mut app = refusing("panic");
    app.click("hide-to-tray");
    app.wait_until(Seen::Hidden);
    assert!(
        app.errors().contains("could not save the window state"),
        "{}",
        app.errors()
    );
    app.tray().choose(TrayEntry::Quit);
    assert!(app.exit().success());
}

/// A shutdown step that fails (`Twist::BrokenStep`) is logged, and the others still run and the window still closes.
#[test]
fn test_a_failed_release_is_logged_and_the_window_still_closes() {
    let mut app = App::drawn(app().environment(TWISTS_ENV, "broken-step"));
    app.post_close();
    assert!(app.exit().success(), "{}", app.log());
    let log = app.log();
    assert!(
        log.contains("closing the settings failed") && log.contains("the settings writer is stuck"),
        "{log}"
    );
    assert!(
        log.contains("resources released, 1 step(s) failed"),
        "{log}"
    );
    assert!(
        log.contains("scheduler stopped") && log.contains("Bounty Board exited code=0"),
        "{log}"
    );
    assert!(!app.shown());
}

/// Each way of quitting saves the window and the tabs first, then runs the shutdown steps once, which write the file:
/// what is in it after the run is what was typed.
#[test]
fn test_every_quit_path_saves_the_window_state_before_the_close_step() {
    for path in ["window close", "tray quit", "close to tray, then tray quit"] {
        let mut app = App::drawn(with_tray(""));
        if path == "close to tray, then tray quit" {
            crate::tray::keep_in_tray(&app);
        }
        typed_in_the_search(&app, "porto");
        if path == "window close" {
            app.post_close();
        } else {
            if path.starts_with("close to tray") {
                app.post_close();
                app.wait_until(Seen::Hidden);
                assert_eq!(said(&app, "shutting down"), 0, "{path}");
            }
            app.tray().choose(TrayEntry::Quit);
        }
        assert!(app.exit().success(), "{path}: {}", app.log());
        assert_eq!(
            saved(app.home())["view"]["regionals"]["query"],
            "porto",
            "{path}"
        );
        assert_eq!(said(&app, "shutting down"), 1, "{path}");
    }
}

/// Windows ends the session: the steps run once, and nothing about it is an error.
#[test]
fn test_a_session_that_ends_with_the_window_is_not_an_error() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};
    let mut app = App::drawn(app());
    assert_eq!(app.send(WM_QUERYENDSESSION, 0), 1);
    app.send(WM_ENDSESSION, 1);
    assert!(app.exit().success());
    assert!(
        app.log().contains("shutting down reason=the session ended"),
        "{}",
        app.log()
    );
    assert_eq!(app.errors(), "");
}

/// The tray's Quit before the window has opened (`Twist::LateWindow` opens it only then) is heard once it has, and
/// closes it.
#[test]
fn test_quit_asked_before_the_window_opened_closes_it_once_it_has() {
    let mut app = App::start(with_tray(",late-window"));
    app.wait_for_log("the window opens once a quit is asked for");
    app.tray().choose(TrayEntry::Quit);
    assert!(app.exit().success(), "{}", app.log());
    let log = app.log();
    let opened = log.find("window ready").expect("the window opened");
    let early = log.find("quit asked before the window opened");
    assert!(early.is_some_and(|early| early > opened), "{log}");
    assert!(
        log.contains("quit requested") && log.contains("Bounty Board exited code=0"),
        "{log}"
    );
    assert_eq!(said(&app, "shutting down"), 1);
    assert_eq!(app.errors(), "");
}

/// Nobody asked: the window stays open, and nothing is shut down.
#[test]
fn test_a_window_nobody_asked_to_quit_stays_open() {
    let mut app = App::drawn(app());
    app.wait_for_log("window ready");
    let frame = app.state().frame();
    app.click("tab-events");
    app.wait_for("still drawn", |state| state.frame() > frame);
    assert!(app.is_running() && app.shown());
    assert!(!app.log().contains("quit requested"), "{}", app.log());
    app.close();
}

/// Python's Flet page refused a hook once quitting; here the window ignores Show and Hide once it is going. Started for
/// the tray, the window opens only once a quit is asked for (`Twist::LateWindow`): the tray's Open, chosen before the
/// Quit, reaches it after the Quit, and finds it going. Its words for that are the detailed log's.
#[test]
fn test_no_hook_reaches_the_page_once_quitting() {
    let launch = with_tray(",late-window")
        .argument("--minimized")
        .environment(LEVEL_ENV, "DEBUG");
    let mut app = App::start(launch);
    app.wait_for_log("the window opens once a quit is asked for");
    let tray = app.tray();
    tray.choose(TrayEntry::Open);
    tray.choose(TrayEntry::Quit);
    assert!(app.exit().success(), "{}", app.log());
    let log = app.log();
    assert!(log.contains("window ready hidden=true"), "{log}");
    assert!(
        log.contains("show skipped: the window is quitting"),
        "{log}"
    );
    assert_eq!(said(&app, "quit requested"), 1);
    assert_eq!(said(&app, "shutting down"), 1);
    assert_eq!(app.errors(), "");
}
