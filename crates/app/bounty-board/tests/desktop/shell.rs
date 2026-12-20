/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.124699
+ Revised: 	2026/12/20 13:08:19.420431
*/

//! The window around the tabs, on the demo world: as drawn, its language and theme, where it was left.

use super::app;
use bounty_board_ui_shared::harness::{App, Appearance, HWND, Show};
use serde_json::Value;
use std::path::Path;
use windows_sys::Win32::{
    Foundation::RECT,
    UI::WindowsAndMessaging::{
        GCLP_HICON, GetClassLongPtrW, GetWindowRect, IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER,
        SetWindowPos,
    },
};

#[test]
fn rendered_the_whole_window_looks_right() {
    let app = App::drawn(app());
    let said = "Checked just now · 2 events · 4 tournaments · 4 store events";
    // The header's figures are read on a thread of their own.
    app.wait_for("the last check", |state| {
        state.page()["header"]["status"] == said
    });
    let looks = [
        ("dark", Appearance::Dark, 1180.0, "en"),
        ("light", Appearance::Light, 1180.0, "en"),
        ("narrow_dark", Appearance::Dark, 760.0, "en"),
        ("narrow_light", Appearance::Light, 760.0, "en"),
        ("narrow_spanish", Appearance::Dark, 760.0, "es"),
    ];
    for (look, appearance, width, language) in looks {
        app.show(Show {
            appearance: Some(appearance),
            width: Some(width),
            language: Some(language),
            ..Show::default()
        });
        app.assert_looks(env!("CARGO_MANIFEST_DIR"), &format!("shell/{look}"));
    }
    app.close();
}

#[test]
fn rendered_a_look_a_test_asks_for_is_drawn_from_the_first_frame() {
    for appearance in ["dark", "light"] {
        let launch = app().argument("--appearance").argument(appearance);
        let app = App::drawn(launch);
        assert_eq!(app.state().page()["appearance"], appearance);
        app.close();
    }
}

#[test]
fn rendered_the_window_goes_down_to_its_least_size() {
    let app = App::drawn(app());
    app.resize(760.0, 520.0);
    let state = app.state();
    for name in ["title", "check-now", "hide-to-tray", "tab-settings"] {
        assert_eq!(state.visible(name), state.whole(name), "{name} is whole");
    }
    app.close();
}

/// The check asked for from the header runs on the demo world and says when it was.
#[test]
fn rendered_a_check_from_the_header_runs_to_its_end() {
    let app = App::drawn(app());
    let before = checks(app.home());
    app.click("check-now");
    app.wait_for("the end of the check", |state| {
        let header = &state.page()["header"];
        checks(app.home()) > before && header["at_work"] == false && header["tone"] == "Quiet"
    });
    app.close();
}

/// How often the made-up site was asked for its events.
fn checks(home: &Path) -> usize {
    let asked = bounty_board::demo::outside::asked(home).into_iter();
    asked
        .filter(|(port, what)| port == "site" && what == "the events list")
        .count()
}

#[test]
fn test_the_window_gets_the_app_icon_when_there_is_one() {
    let app = App::drawn(app());
    // SAFETY: asked of the window of the process this test started.
    let icon = unsafe { GetClassLongPtrW(app.window(), GCLP_HICON) };
    assert_ne!(icon, 0);
    app.close();
}

fn place(window: HWND) -> [i32; 4] {
    let mut place = RECT::default();
    // SAFETY: the window of the process this test started; the rectangle outlives the call.
    let read = unsafe { GetWindowRect(window, &raw mut place) };
    assert_ne!(read, 0, "where the window is");
    [place.left, place.top, place.right, place.bottom]
}

fn saved(home: &Path) -> Value {
    let text = std::fs::read_to_string(home.join("settings.json")).expect("the settings file");
    serde_json::from_str(&text).expect("settings")
}

/// Close it, keeping its folder, and start it there again, until it is drawn.
fn again(app: App) -> App {
    let home = app.close_and_keep();
    let app = App::start_in(home, super::app());
    app.wait_for("the window", |state| state.frame() > 0);
    app
}

fn saved_place(home: &Path) -> Value {
    saved(home)["view"]["window"].clone()
}

/// The window as it opens, moved and resized; and where it is now.
fn moved() -> (App, [i32; 4]) {
    let app = App::drawn(app());
    let window = app.window();
    let (left, top) = (140, 90);
    let flags = SWP_NOACTIVATE | SWP_NOZORDER;
    // SAFETY: the cloaked window of the process this test started, moved without activating it.
    let moved = unsafe { SetWindowPos(window, std::ptr::null_mut(), left, top, 1300, 700, flags) };
    assert_ne!(moved, 0);
    app.wait_for("the new size", |state| state.size()[0] > 1200.0);
    let first = place(window);
    assert_eq!(first, [left, top, left + 1300, top + 700]);
    (app, first)
}

/// gpui opens the window at its normal place and has Windows maximize it right after.
fn assert_opens_maximized(app: &App) {
    let window = app.window();
    app.wait_for("the window to fill the screen", |_| {
        // SAFETY: asked of the window of the process this test started.
        unsafe { IsZoomed(window) != 0 }
    });
}

/// Moved and resized, closed, and opened where it was; closed there again, it hasn't crept. Maximized before it is
/// closed, it keeps the normal size and place it goes back to, and opens maximized.
#[test]
fn test_moves_and_resizes_are_saved_on_close() {
    let (app, first) = moved();
    let app = again(app);
    let kept = saved_place(app.home());
    assert_eq!(kept["maximized"], false);
    assert_eq!(place(app.window()), first);
    let app = again(app);
    assert_eq!(place(app.window()), first);
    assert_eq!(saved_place(app.home()), kept);
    app.maximize();
    let mut maximized = kept;
    maximized["maximized"] = true.into();
    let app = again(app);
    assert_eq!(saved_place(app.home()), maximized, "its normal place too");
    assert_opens_maximized(&app);
    let app = again(app);
    assert_eq!(saved_place(app.home()), maximized);
    assert_opens_maximized(&app);
    app.restore();
    assert_eq!(place(app.window()), first);
    app.close();
}

/// Windows moves a window it minimizes, and gpui then says it isn't maximized: closed from the taskbar, quit from the
/// tray or ended with the session, it opened small the next time.
#[test]
fn regression_a_maximized_window_that_is_minimized_opens_maximized_again() {
    let (app, first) = moved();
    app.maximize();
    app.minimize();
    let app = again(app);
    assert_eq!(saved_place(app.home())["maximized"], true);
    assert_opens_maximized(&app);
    let kept = saved_place(app.home());
    app.minimize();
    let app = again(app);
    assert_eq!(saved_place(app.home()), kept);
    assert_opens_maximized(&app);
    app.restore();
    assert_eq!(place(app.window()), first, "where it was before all that");
    app.minimize();
    let app = again(app);
    assert_eq!(saved_place(app.home())["maximized"], false);
    assert_eq!(
        place(app.window()),
        first,
        "not where Windows puts a minimized one"
    );
    app.close();
}

#[test]
fn rendered_the_tab_the_theme_and_the_language_are_there_after_a_restart() {
    let app = App::drawn(app());
    app.show(Show {
        tab: Some("products"),
        theme: Some("nord"),
        language: Some("es"),
        ..Show::default()
    });
    let app = again(app);
    let state = app.state();
    let page = state.page();
    let shown = [&page["tab"], &page["theme"], &page["language"]];
    assert_eq!(shown, ["products", "nord", "es"]);
    app.close();
}
