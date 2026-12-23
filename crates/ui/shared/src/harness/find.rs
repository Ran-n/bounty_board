/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.197010
+ Revised: 	2026/12/21 09:00:31.222064
*/

//! The window of a process the tests started: by process ID, never by title alone, so no other window is touched.

use super::tray::TRAY_CLASS;
use crate::TITLE;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::{
        EnumWindows, GWL_STYLE, GetClassNameW, GetWindowLongPtrW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, WS_CHILD,
    },
};

/// Which windows a search looks at: only one on the screen (cloaked or not), or one hidden too.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Among {
    Shown,
    HiddenToo,
}

struct Search {
    process: u32,
    among: Among,
    found: Option<HWND>,
}

/// The process's window, while it is shown.
pub(super) fn window_of(process: u32) -> Option<HWND> {
    search(process, Among::Shown)
}

/// The process's window, also while it is hidden (in the tray, or started so).
pub(super) fn any_window_of(process: u32) -> Option<HWND> {
    search(process, Among::HiddenToo)
}

fn search(process: u32, among: Among) -> Option<HWND> {
    let mut search = Search {
        process,
        among,
        found: None,
    };
    // SAFETY: the callback reads `search` only during this call.
    unsafe { EnumWindows(Some(visit), (&raw mut search) as LPARAM) };
    search.found
}

/// Whether `window` is on the screen: neither hidden nor gone.
pub(super) fn is_shown(window: HWND) -> bool {
    // SAFETY: Windows answers false for a handle that is no window any more.
    unsafe { IsWindowVisible(window) != 0 }
}

unsafe extern "system" fn visit(window: HWND, lparam: LPARAM) -> i32 {
    // SAFETY: `lparam` is the `Search` `window_of` passed, alive for the enumeration.
    let search = unsafe { &mut *(lparam as *mut Search) };
    let mut process = 0;
    // SAFETY: a window handle Windows gave; `process` outlives the call.
    unsafe { GetWindowThreadProcessId(window, &raw mut process) };
    // SAFETY: as above.
    let style = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32;
    // SAFETY: as above.
    let visible = search.among == Among::HiddenToo || unsafe { IsWindowVisible(window) } != 0;
    if process == search.process && visible && style & WS_CHILD == 0 && title(window) == TITLE {
        search.found = Some(window);
        return 0;
    }
    1
}

/// The hidden window of the process's tray icon, once it has one.
pub(super) fn tray_window_of(process: u32) -> Option<HWND> {
    let mut search = Search {
        process,
        among: Among::HiddenToo,
        found: None,
    };
    // SAFETY: the callback reads `search` only during this call.
    unsafe { EnumWindows(Some(visit_tray), (&raw mut search) as LPARAM) };
    search.found
}

unsafe extern "system" fn visit_tray(window: HWND, lparam: LPARAM) -> i32 {
    // SAFETY: `lparam` is the `Search` `tray_window_of` passed, alive for the enumeration.
    let search = unsafe { &mut *(lparam as *mut Search) };
    let mut process = 0;
    // SAFETY: a window handle Windows gave; `process` outlives the call.
    unsafe { GetWindowThreadProcessId(window, &raw mut process) };
    if process == search.process && class(window) == TRAY_CLASS {
        search.found = Some(window);
        return 0;
    }
    1
}

fn class(window: HWND) -> String {
    let mut text = [0u16; 64];
    // SAFETY: the buffer's length is given.
    let length = unsafe { GetClassNameW(window, text.as_mut_ptr(), 64) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

fn title(window: HWND) -> String {
    let mut text = [0u16; 128];
    // SAFETY: the buffer's length is given.
    let length = unsafe { GetWindowTextW(window, text.as_mut_ptr(), 128) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}
