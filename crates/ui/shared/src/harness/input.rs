/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.229394
+ Revised: 	2026/12/24 11:17:48.901833
*/

//! Input posted to the window: the messages Windows sends for a mouse or keyboard, without touching either.

use super::{App, State};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    Graphics::Gdi::ClientToScreen,
    UI::WindowsAndMessaging::{
        GetForegroundWindow, IsIconic, IsZoomed, PostMessageW, SC_MAXIMIZE, SC_MINIMIZE,
        SC_RESTORE, SendMessageW, WM_CHAR, WM_CLOSE, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSCOMMAND,
    },
};

/// `MK_LBUTTON`: the left button is down, in a mouse message.
const LEFT_DOWN: WPARAM = 1;
/// `MK_RBUTTON`.
const RIGHT_DOWN: WPARAM = 2;
/// `WHEEL_DELTA`: one notch of the wheel.
const NOTCH: i32 = 120;
/// Moves between the press and the release of a drag.
const DRAG_STEPS: u32 = 8;
/// How long an element may keep moving away from the pointer: as long as any other wait for the window.
const AIM_WAIT: Duration = Duration::from_secs(30);

/// A key pressed on its own, by its Windows virtual-key code; one with Ctrl, Shift or Alt is [`App::shortcut`]'s.
#[derive(Clone, Copy, Debug)]
#[repr(u8)]
pub enum Key {
    Backspace = 0x08,
    Tab = 0x09,
    Enter = 0x0d,
    Escape = 0x1b,
    Space = 0x20,
    End = 0x23,
    Home = 0x24,
    Left = 0x25,
    Up = 0x26,
    Right = 0x27,
    Down = 0x28,
    Delete = 0x2e,
}

/// Wheel notches. How far one scrolls is the user's own setting in Windows, so a test checks that the page moved
/// or what came into sight, never by how much.
#[derive(Clone, Copy, Debug)]
pub enum Notches {
    Up(u8),
    Down(u8),
}

impl App {
    /// Click the middle of the part in sight of the element called `name`, where it is once the pointer is there
    /// ([`App::aim`]).
    pub fn click(&self, name: &str) {
        let point = self.aim(name);
        self.press_and_release(point);
    }

    /// Click a point, in pixels from the inside's top left corner (a place on the map; anything named is
    /// [`App::click`]'s).
    pub fn click_at(&self, point: (f64, f64)) {
        self.mouse(WM_MOUSEMOVE, 0, point);
        self.handled();
        self.press_and_release(point);
    }

    fn press_and_release(&self, point: (f64, f64)) {
        self.mouse(WM_LBUTTONDOWN, LEFT_DOWN, point);
        self.handled();
        self.mouse(WM_LBUTTONUP, 0, point);
    }

    /// Rest the pointer on the middle of the element called `name` and answer that point once the frame drawn after
    /// the move still has the element under it: gpui finds what a press is on in the last frame drawn, and a page that
    /// is still settling moves things between the frame a place was read in and the press. The header's notice went
    /// 317 px to the left in the frame after it was read, when the status line beside it got its words, and the click
    /// landed on the status line (2026-12-22, `updates::*` on GitHub's runners).
    fn aim(&self, name: &str) -> (f64, f64) {
        let deadline = Instant::now() + AIM_WAIT;
        let mut point = self.centre_of(name);
        loop {
            self.mouse(WM_MOUSEMOVE, 0, point);
            self.handled();
            let state = self.state();
            match state.visible(name) {
                Some(place) if place.contains(point) => return point,
                Some(place) => point = place.centre(),
                None => point = self.centre_of(name),
            }
            assert!(
                Instant::now() < deadline,
                "{name:?} never stood still under the pointer; the window says {state:?}"
            );
        }
    }

    /// Wait until the window has handled everything posted so far and drawn the frame it made, as a person's move,
    /// press and release are apart in time.
    fn handled(&self) {
        self.ask(&serde_json::json!({"command": "presented"}));
    }

    /// Click a point twice, as fast as a double click: the pointer rests there first, and the two clicks follow back
    /// to back, well within the system's double-click time (waiting for a frame between them could pass it on a slow
    /// runner).
    pub fn double_click(&self, point: (f64, f64)) {
        self.mouse(WM_MOUSEMOVE, 0, point);
        self.handled();
        for _ in 0..2 {
            self.mouse(WM_LBUTTONDOWN, LEFT_DOWN, point);
            self.mouse(WM_LBUTTONUP, 0, point);
        }
    }

    /// Click the element called `name` with the right button.
    pub fn right_click(&self, name: &str) {
        let point = self.aim(name);
        self.mouse(WM_RBUTTONDOWN, RIGHT_DOWN, point);
        self.handled();
        self.mouse(WM_RBUTTONUP, 0, point);
    }

    /// Move the pointer gpui sees onto the element called `name`, where it is once the pointer is there.
    pub fn hover(&self, name: &str) {
        self.aim(name);
    }

    /// Move the pointer gpui sees to a point, such as an empty one before a capture.
    pub fn hover_at(&self, point: (f64, f64)) {
        self.mouse(WM_MOUSEMOVE, 0, point);
    }

    /// Rest the pointer gpui sees where nothing answers it, so no hover or hint is drawn into a picture. Windows tells a
    /// window that appears or changes size under the real pointer where that pointer is, even a cloaked one: left at
    /// the centre of the screen, it drew a centred window's button as hovered.
    pub fn rest_pointer(&self) {
        let [width, _] = self.state().size();
        self.hover_at((width - 6.0, 6.0));
    }

    /// Press at one point, move in steps with the left button held, and release at the other.
    pub fn drag(&self, from: (f64, f64), to: (f64, f64)) {
        self.hold(from, to);
        self.release(to);
    }

    /// Press at one point, move in steps to the other and keep the left button down there ([`App::release`]).
    pub fn hold(&self, from: (f64, f64), to: (f64, f64)) {
        self.mouse(WM_MOUSEMOVE, 0, from);
        self.mouse(WM_LBUTTONDOWN, LEFT_DOWN, from);
        for step in 1..=DRAG_STEPS {
            let part = f64::from(step) / f64::from(DRAG_STEPS);
            let at = |from: f64, to: f64| from + (to - from) * part;
            let here = (at(from.0, to.0), at(from.1, to.1));
            self.mouse(WM_MOUSEMOVE, LEFT_DOWN, here);
        }
    }

    /// Let the left button go, and wait until the window has handled the whole drag. The tests' commands are
    /// gpui tasks, and gpui runs every task waiting whenever it runs one: a command sent next (a Ctrl+C) can run
    /// before the drag's posted messages, and copy before anything was selected.
    pub fn release(&self, at: (f64, f64)) {
        self.mouse(WM_LBUTTONUP, 0, at);
        self.handled();
    }

    /// Type into the focused field. The field takes characters once a frame was drawn with it focused: wait for
    /// the page to say it is ([`App::wait_for`]) after the click that focuses it.
    pub fn type_text(&self, text: &str) {
        for unit in text.encode_utf16() {
            post(self.window(), WM_CHAR, WPARAM::from(unit), 1);
        }
    }

    /// Press and release one key.
    pub fn press(&self, key: Key) {
        post(self.window(), WM_KEYDOWN, key as WPARAM, 1);
        self.only_up(key);
    }

    /// Release a key whose press the app never heard of, as happens with one an input method took.
    pub fn only_up(&self, key: Key) {
        const UP: LPARAM = 0xC000_0001;
        post(self.window(), WM_KEYUP, key as WPARAM, UP);
    }

    /// Turn the wheel over the element called `name`, and wait until the window has handled every notch and drawn
    /// where they end: a test that looked after the first of two would turn it again, and stop too far.
    pub fn wheel(&self, name: &str, notches: Notches) {
        let window = self.window();
        let (x, y) = self.centre_of(name);
        let mut point = POINT {
            x: x.round() as i32,
            y: y.round() as i32,
        };
        // Unlike the other mouse messages, the wheel's carries screen coordinates.
        // SAFETY: a window of the process this test started; `point` outlives the call.
        assert_ne!(unsafe { ClientToScreen(window, &raw mut point) }, 0);
        let (turn, times) = match notches {
            Notches::Up(times) => (NOTCH, times),
            Notches::Down(times) => (-NOTCH, times),
        };
        for _ in 0..times {
            let turn = (turn << 16) as u32 as WPARAM;
            post(window, WM_MOUSEWHEEL, turn, pair(point.x, point.y));
        }
        self.handled();
    }

    /// Ask the window to close, as its cross does.
    pub fn post_close(&self) {
        post(self.window(), WM_CLOSE, 0, 0);
    }

    /// Fill the screen, as the window's own button does, and wait until it does.
    pub fn maximize(&self) {
        self.command(SC_MAXIMIZE, |window| {
            // SAFETY: asked of the window of the process this test started.
            unsafe { IsZoomed(window) != 0 }
        });
    }

    /// Go down to the taskbar, as the window's own button does, and wait until it has.
    pub fn minimize(&self) {
        self.command(SC_MINIMIZE, |window| {
            // SAFETY: asked of the window of the process this test started.
            unsafe { IsIconic(window) != 0 }
        });
    }

    /// Go back from the whole screen to the normal place, as the window's own button does, and wait until it has.
    pub fn restore(&self) {
        self.command(SC_RESTORE, |window| {
            // SAFETY: asked of the window of the process this test started.
            unsafe { IsZoomed(window) == 0 && IsIconic(window) == 0 }
        });
    }

    /// Give the window a command of its title bar, until it is `done`. It stays cloaked and never takes the focus.
    fn command(&self, command: u32, done: impl Fn(HWND) -> bool) {
        let window = self.window();
        post(window, WM_SYSCOMMAND, command as WPARAM, 0);
        self.wait_for("the window to do as its title bar says", |_| done(window));
        // SAFETY: asks Windows which window is in use.
        assert_ne!(unsafe { GetForegroundWindow() }, window, "the user's focus");
    }

    /// Send `message` and wait for the window's answer, as Windows does for the session's end.
    pub fn send(&self, message: u32, wparam: WPARAM) -> isize {
        // SAFETY: a window of the process this test started; a message without pointers.
        unsafe { SendMessageW(self.window(), message, wparam, 0) }
    }

    fn centre_of(&self, name: &str) -> (f64, f64) {
        let here = |state: &State| state.visible(name).is_some();
        let state = self.wait_for(&format!("{name:?} in sight"), here);
        state.visible(name).expect("just seen").centre()
    }

    fn mouse(&self, message: u32, buttons: WPARAM, (x, y): (f64, f64)) {
        let place = pair(x.round() as i32, y.round() as i32);
        post(self.window(), message, buttons, place);
    }
}

/// `MAKELPARAM`: two signed 16-bit coordinates.
fn pair(x: i32, y: i32) -> LPARAM {
    let word = |value: i32| value as u32 & 0xffff;
    ((word(y) << 16) | word(x)) as LPARAM
}

fn post(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) {
    // SAFETY: a window of the process this test started; a message without pointers.
    let posted = unsafe { PostMessageW(window, message, wparam, lparam) };
    assert_ne!(posted, 0, "message {message:#x} was not taken");
}
