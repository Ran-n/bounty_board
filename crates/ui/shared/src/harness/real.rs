/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:30.959444
+ Revised: 	2026/12/23 18:52:33.800407
*/

//! The user's real mouse and keyboard, for the few things posted messages can't show: dragging the window by its title
//! (Windows moves it, not the app), a click on the tray icon (the notification area tells the icon only of a click it
//! saw), the foreground and its keyboard, and an input method (its language switched by `language`, its switch by
//! `ime`). Only the ignored `desktop_real` tests use it, run alone and with nobody at the computer: it takes over the
//! cursor and the keyboard while it runs, and the window must be shown (`BOUNTY_BOARD_SHOW_TEST_WINDOW=1`). Nothing
//! here waits for a time: what is sent is queued in order, and a test waits for its effect on the window's state.

use super::App;
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
            MAPVK_VK_TO_VSC, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
            MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT,
            MapVirtualKeyW, SendInput,
        },
        WindowsAndMessaging::{
            GUI_INMOVESIZE, GUITHREADINFO, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo,
            GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId, SM_CXVIRTUALSCREEN,
            SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_RESTORE,
            SetForegroundWindow, ShowWindow,
        },
    },
};

/// `VK_MENU`, `VK_CONTROL`: Alt and Ctrl.
pub const ALT: u16 = 0x12;
pub const CONTROL: u16 = 0x11;
/// `WHEEL_DELTA`: one notch of the wheel.
const NOTCH: i32 = 120;
/// How often the window is looked at while waiting for it.
const LOOK_EVERY: Duration = Duration::from_millis(20);
/// How long the window may take to come to the front, or Windows to start or end moving it.
const WINDOW_WAIT: Duration = Duration::from_secs(5);

/// The real mouse and keyboard over one app's window.
pub struct RealInput<'a> {
    app: &'a App,
}

impl App {
    /// The real mouse and keyboard over this window: for `desktop_real` tests only.
    pub fn real_input(&self) -> RealInput<'_> {
        RealInput { app: self }
    }
}

impl RealInput<'_> {
    /// Bring the window to the front, with the keyboard; fails when Windows won't.
    pub fn to_front(&self) {
        let window = self.app.window();
        // SAFETY: the window of the process this test started.
        unsafe { ShowWindow(window, SW_RESTORE) };
        // SAFETY: as above.
        if unsafe { GetForegroundWindow() } == window {
            return; // an Alt tap now would open the window's system menu
        }
        // Windows lets only the app in front hand the foreground over; a tapped Alt counts as the user's input.
        self.chord(&[ALT]);
        // SAFETY: as above.
        unsafe { SetForegroundWindow(window) };
        // SAFETY: as above.
        wait_until("the window to come to the front", || unsafe {
            GetForegroundWindow() == window
        });
    }

    /// A left click in the middle of the part in sight of the element called `name`.
    pub fn click(&self, name: &str) {
        self.click_on_screen(self.on_screen(name));
    }

    /// A left click at `at`, in pixels of the whole desktop.
    pub fn click_on_screen(&self, at: (i32, i32)) {
        move_to(at);
        mouse(MOUSEEVENTF_LEFTDOWN, 0);
        mouse(MOUSEEVENTF_LEFTUP, 0);
    }

    /// Press the left button on the window's title bar, move by `by` in small steps and let go: Windows moves it. The
    /// rest of the steps wait until Windows is moving the window, and the call until it has stopped.
    pub fn drag_by_the_title_bar(&self, by: (i32, i32)) {
        let window = self.app.window();
        let mut frame = RECT::default();
        // SAFETY: the window of the process this test started; `frame` outlives the call.
        assert_ne!(unsafe { GetWindowRect(window, &raw mut frame) }, 0);
        let inside = client_to_screen(window, (0, 0));
        let (x, y) = (inside.0 + 200, (frame.top + inside.1) / 2);
        move_to((x, y));
        mouse(MOUSEEVENTF_LEFTDOWN, 0);
        // A move that Windows handles before it has begun to watch the press is lost: the first one is made anew, there
        // and back, until the window is moving.
        let nudged = Cell::new(false);
        wait_until("Windows to move the window", || {
            let step = if nudged.replace(!nudged.get()) { 2 } else { 1 };
            move_to((x + by.0 * step / 10, y + by.1 * step / 10));
            is_moving(window)
        });
        for step in 2..=10 {
            move_to((x + by.0 * step / 10, y + by.1 * step / 10));
        }
        mouse(MOUSEEVENTF_LEFTUP, 0);
        wait_until("Windows to stop moving the window", || !is_moving(window));
    }

    /// Turn the wheel over the element called `name`: `notches` down, or up when below zero.
    pub fn wheel(&self, name: &str, notches: i32) {
        move_to(self.on_screen(name));
        let turn = if notches > 0 { -NOTCH } else { NOTCH };
        for _ in 0..notches.abs() {
            mouse(MOUSEEVENTF_WHEEL, turn as u32);
        }
    }

    /// Press `keys` together, by their virtual-key codes (such as Ctrl and A), then let them go in reverse order.
    pub fn chord(&self, keys: &[u16]) {
        let presses = keys.iter().map(|&key| keyboard(key, 0));
        let releases = keys.iter().rev().map(|&key| keyboard(key, KEYEVENTF_KEYUP));
        send(&presses.chain(releases).collect::<Vec<_>>());
    }

    /// Press and release each of `keys` in turn.
    pub fn keys(&self, keys: &[u16]) {
        for &key in keys {
            self.chord(&[key]);
        }
    }

    /// The middle of the element called `name`, in pixels of the whole desktop, once it is in sight: as
    /// [`App::click`], it waits until the window has drawn it, rather than failing on a frame from before.
    fn on_screen(&self, name: &str) -> (i32, i32) {
        let here = |state: &super::State| state.visible(name).is_some();
        let state = self.app.wait_for(&format!("{name:?} in sight"), here);
        let place = state.visible(name).expect("just seen");
        let (x, y) = place.centre();
        client_to_screen(self.app.window(), (x.round() as i32, y.round() as i32))
    }
}

/// Wait until `done`, failing after [`WINDOW_WAIT`] saying what was waited for.
fn wait_until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + WINDOW_WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "waited in vain for {what}");
        std::thread::sleep(LOOK_EVERY);
    }
}

/// Whether Windows' own loop that moves or sizes a window is running on `window`'s thread.
fn is_moving(window: HWND) -> bool {
    // SAFETY: a window of the process this test started; its process ID isn't asked for.
    let thread = unsafe { GetWindowThreadProcessId(window, std::ptr::null_mut()) };
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` outlives the call, its size set.
    let asked = unsafe { GetGUIThreadInfo(thread, &raw mut info) };
    assert_ne!(asked, 0, "{}", std::io::Error::last_os_error());
    info.flags & GUI_INMOVESIZE != 0
}

/// `at`, in pixels of `window`'s inside, in pixels of the whole desktop.
pub(super) fn client_to_screen(window: HWND, (x, y): (i32, i32)) -> (i32, i32) {
    let mut point = POINT { x, y };
    // SAFETY: a window of the process this test started; `point` outlives the call.
    assert_ne!(unsafe { ClientToScreen(window, &raw mut point) }, 0);
    (point.x, point.y)
}

/// The middle of `rect`.
pub(super) fn middle(rect: &RECT) -> (i32, i32) {
    ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2)
}

/// Move the cursor to `at` as mouse input, which Windows' own move loop of a dragged window follows (a cursor set is
/// not input), and check it got there.
fn move_to((x, y): (i32, i32)) {
    // SAFETY: plain questions about the desktop.
    let metric = |which| unsafe { GetSystemMetrics(which) };
    let (left, top) = (metric(SM_XVIRTUALSCREEN), metric(SM_YVIRTUALSCREEN));
    let (width, height) = (metric(SM_CXVIRTUALSCREEN), metric(SM_CYVIRTUALSCREEN));
    let normal = |at: i32, start: i32, size: i32| (at - start) * 65535 / (size - 1).max(1);
    let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    let normalised = (normal(x, left, width), normal(y, top, height));
    send(&[mouse_input(flags, normalised, 0)]);
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: `at` outlives the call.
    unsafe { GetCursorPos(&raw mut at) };
    // A normalised move can land a pixel off on a desktop of several screens: a small relative one corrects it.
    if (at.x, at.y) != (x, y) {
        let nudge = |dx, dy| send(&[mouse_input(MOUSEEVENTF_MOVE, (dx, dy), 0)]);
        nudge(x - at.x, y - at.y);
    }
}

fn mouse(flags: u32, data: u32) {
    send(&[mouse_input(flags, (0, 0), data)]);
}

fn mouse_input(flags: u32, (dx, dy): (i32, i32), data: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// A key's press or release, with its scan code: gpui reads the key from it too.
fn keyboard(key: u16, flags: u32) -> INPUT {
    // SAFETY: a plain question about the keyboard layout.
    let scan = unsafe { MapVirtualKeyW(u32::from(key), MAPVK_VK_TO_VSC) } as u16;
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) {
    let size = std::mem::size_of::<INPUT>() as i32;
    // SAFETY: `inputs` is a live slice of `INPUT`s of the size given.
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size) };
    assert_eq!(
        sent as usize,
        inputs.len(),
        "{}",
        std::io::Error::last_os_error()
    );
}
