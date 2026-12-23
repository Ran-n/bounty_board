/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:31.198011
+ Revised: 	2026/12/21 09:00:31.566287
*/

//! The tray icon of a process the tests started, clicked as the notification area clicks it: Windows tells the icon's
//! hidden window with a message, and the harness posts that same message. Nothing of the real mouse or keyboard is
//! used, and the menu is never opened (that would take the foreground): an entry is picked with the command its menu
//! would send. The real menu, opened by a right click, is `desktop_real`'s.

use super::find::tray_window_of;
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    UI::{
        Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect},
        WindowsAndMessaging::{PostMessageW, WM_COMMAND, WM_LBUTTONUP, WM_RBUTTONUP},
    },
};

/// What `tray-icon` asks Windows to tell its window of the pointer on the icon (`WM_USER_TRAYICON`).
const TRAY_MESSAGE: u32 = 6002;
/// The window class `tray-icon` gives each icon's window.
pub(super) const TRAY_CLASS: &str = "tray_icon_app";
/// How long the icon may take to be shown.
const ICON_WAIT: Duration = Duration::from_secs(60);
/// The first command `muda` gives a menu entry; the next ones follow in the order they are made.
const FIRST_COMMAND: u16 = 1000;

/// An entry of the tray's menu, in its order: Open, Check now, a separator, Quit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEntry {
    Open,
    CheckNow,
    Quit,
}

impl TrayEntry {
    /// The command a click on it sends the icon's window: one for each entry made, the separator before Quit
    /// included.
    pub fn command(self) -> u16 {
        FIRST_COMMAND
            + match self {
                Self::Open => 0,
                Self::CheckNow => 1,
                Self::Quit => 3,
            }
    }
}

/// The tray icon of one process.
pub struct Tray {
    process: u32,
}

impl Tray {
    pub(super) fn of(process: u32) -> Self {
        Self { process }
    }

    /// A left click on the icon: its menu's default entry, Open.
    pub fn click(&self) {
        self.post(TRAY_MESSAGE, 0, WM_LBUTTONUP as LPARAM);
    }

    /// `entry` picked in the icon's menu.
    pub fn choose(&self, entry: TrayEntry) {
        self.post(WM_COMMAND, WPARAM::from(entry.command()), 0);
    }

    /// [`choose`](Self::choose), unless the icon is gone: whether the command was posted.
    pub fn try_choose(&self, entry: TrayEntry) -> bool {
        let Some(window) = tray_window_of(self.process) else {
            return false;
        };
        // SAFETY: a window of the process this test started, or none any more; the message carries no pointer.
        unsafe { PostMessageW(window, WM_COMMAND, WPARAM::from(entry.command()), 0) != 0 }
    }

    /// The release of a right click, which opens the menu at the pointer: for `desktop_real` only, since the menu takes
    /// the foreground.
    pub fn right_click(&self) {
        self.post(TRAY_MESSAGE, 0, WM_RBUTTONUP as LPARAM);
    }

    /// The middle of the icon, in pixels of the whole desktop; `None` while it sits in the overflow area, where the
    /// notification area tells no place.
    pub fn on_screen(&self) -> Option<(i32, i32)> {
        let window = self.window();
        (0..16).find_map(|id| {
            let icon = NOTIFYICONIDENTIFIER {
                cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
                hWnd: window,
                uID: id,
                ..NOTIFYICONIDENTIFIER::default()
            };
            let mut place = RECT::default();
            // SAFETY: both point to live values for the call.
            let found = unsafe { Shell_NotifyIconGetRect(&raw const icon, &raw mut place) } == 0;
            found.then(|| super::real::middle(&place))
        })
    }

    /// The icon's window, once there is one.
    pub fn window(&self) -> HWND {
        let deadline = Instant::now() + ICON_WAIT;
        loop {
            if let Some(window) = tray_window_of(self.process) {
                return window;
            }
            assert!(
                Instant::now() < deadline,
                "process {} has no tray icon",
                self.process
            );
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    fn post(&self, message: u32, wparam: WPARAM, lparam: LPARAM) {
        let window = self.window();
        // SAFETY: a window of the process this test started; the message carries no pointer.
        let posted = unsafe { PostMessageW(window, message, wparam, lparam) };
        assert_ne!(posted, 0, "{}", std::io::Error::last_os_error());
    }
}
