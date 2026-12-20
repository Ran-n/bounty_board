/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.197010
+ Revised: 	2026/12/20 02:48:23.132252
*/

//! The window of a process the tests started: by process ID, never by title alone, so no other window is touched.

use crate::TITLE;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::{
        EnumWindows, GWL_STYLE, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible, WS_CHILD,
    },
};

struct Search {
    process: u32,
    found: Option<HWND>,
}

pub(super) fn window_of(process: u32) -> Option<HWND> {
    let mut search = Search {
        process,
        found: None,
    };
    // SAFETY: the callback reads `search` only during this call.
    unsafe { EnumWindows(Some(visit), (&raw mut search) as LPARAM) };
    search.found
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
    let visible = unsafe { IsWindowVisible(window) } != 0;
    if process == search.process && visible && style & WS_CHILD == 0 && title(window) == TITLE {
        search.found = Some(window);
        return 0;
    }
    1
}

fn title(window: HWND) -> String {
    let mut text = [0u16; 128];
    // SAFETY: the buffer's length is given.
    let length = unsafe { GetWindowTextW(window, text.as_mut_ptr(), 128) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}
