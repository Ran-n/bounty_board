/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.577737
+ Revised: 	2026/12/20 13:58:34.026548
*/

//! The driven window itself: its size, its answers, how it ends, and that it stays out of the user's way.

use super::probe;
use bounty_board_ui_shared::harness::{App, HWND, Launch};
use serde_json::json;
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowRect, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    },
};

#[test]
fn rendered_the_window_takes_the_size_asked_for() {
    let app = probe::open();
    app.resize(760.0, 520.0);
    let state = app.state();
    let button = state.visible("button").expect("in sight");
    assert!((button.left, button.width) == (16.0, 728.0), "{button:?}");
    app.close();
}

/// Where Windows says the window is: left, top, width and height.
fn area(window: HWND) -> [i32; 4] {
    let mut place = RECT::default();
    // SAFETY: the window of the process this test started, and a rectangle that outlives the call.
    assert_ne!(unsafe { GetWindowRect(window, &raw mut place) }, 0);
    let (width, height) = (place.right - place.left, place.bottom - place.top);
    [place.left, place.top, width, height]
}

/// The sign-in window opens over the app wherever it is, left of the main screen included, as on a second one.
#[test]
fn rendered_the_window_says_where_it_is_on_the_screens() {
    let app = probe::open();
    let window = app.window();
    for (left, top) in [(40, 60), (-300, 90)] {
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        // SAFETY: the window of the process this test started; it stays cloaked and is not brought forward.
        let moved = unsafe { SetWindowPos(window, std::ptr::null_mut(), left, top, 0, 0, flags) };
        assert_ne!(moved, 0, "it moves");
        app.click("button"); // the state is of a drawn frame
        let place = area(window);
        assert_eq!(place[..2], [left, top]);
        app.wait_for("its place", |state| state.page()["area"] == json!(place));
    }
    app.close();
}

/// Minimized it has no place of its own: Windows puts it far off every screen.
#[test]
fn rendered_a_minimized_window_says_no_place() {
    let app = probe::open();
    assert!(app.state().page()["area"].is_array());
    app.minimize();
    app.wait_for("no place", |state| state.page()["area"].is_null());
}

/// Two captures of the frame before matched, so a capture right after the state had changed showed what was there
/// before: gpui hands a frame over only once no input waits, long after the state told of it when frames are slow.
#[test]
fn regression_a_capture_shows_what_the_state_says() {
    let app = probe::open();
    app.click("heavy");
    app.wait_for("the change", |state| state.page()["heavy"] == true);
    let [_, red, green, blue] = probe::HEAVY.to_be_bytes();
    let shown = app.picture().get_pixel(1000, 780).0;
    assert_eq!(shown, [red, green, blue]);
    app.close();
}

#[test]
fn rendered_the_driven_window_is_cloaked_and_never_in_front() {
    let app = probe::open();
    app.click("button");
    app.wait_for("the click", |state| state.page()["clicks"] == 1);
    let window = app.window();
    if std::env::var("BOUNTY_BOARD_SHOW_TEST_WINDOW").as_deref() != Ok("1") {
        assert_ne!(cloaked(window), 0, "it would show on the user's screen");
    }
    // SAFETY: asks which window is in front; no arguments.
    assert_ne!(unsafe { GetForegroundWindow() }, window);
    app.close();
}

fn cloaked(window: HWND) -> u32 {
    let mut value = 0u32;
    // SAFETY: a window of the process this test started, and a DWORD of the size given.
    let result = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED as u32,
            (&raw mut value).cast(),
            size_of::<u32>() as u32,
        )
    };
    assert_eq!(result, 0, "DWM answers");
    value
}

#[test]
fn lifecycle_the_window_quits_when_its_test_lets_go_of_it() {
    let mut app = probe::open();
    app.let_go();
    assert!(app.exit().success());
}

#[test]
#[should_panic(expected = "not a key")]
fn rendered_a_shortcut_that_names_no_key_is_refused() {
    probe::open().shortcut("a-b");
}

#[test]
#[should_panic(expected = "the page has a bug")]
fn rendered_a_page_that_panics_says_so_in_its_tests_failure() {
    let app = App::start(Launch::page("probe::broken_page"));
    app.state();
}
