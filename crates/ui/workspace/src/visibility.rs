/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:03:38.953850
+ Revised: 	2026/12/20 13:58:34.147033
*/

//! Hiding the window and showing it again. gpui 0.2.2 can't on Windows (its `hide` does nothing there), so Windows is
//! asked itself.

#[cfg(windows)]
use bounty_board_ui_shared::native;
use gpui::Window;

#[cfg(not(windows))]
const TARGET: &str = "bounty_board::window";

/// Takes the window off the screen and the taskbar; it lives on.
pub fn hide(window: &Window) {
    set(window, Put::Away);
}

/// Puts the window back where it was, also when it was minimized.
pub fn show(window: &Window) {
    set(window, Put::Back);
}

/// Whether the window is down in the taskbar. gpui then says it is neither maximized nor where it was.
pub fn is_minimized(window: &Window) -> bool {
    #[cfg(windows)]
    let minimized = native::handle_of(window).is_some_and(|handle| {
        // SAFETY: the app's own window, alive while gpui lends it.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(handle) != 0 }
    });
    #[cfg(not(windows))]
    let minimized = {
        let _ = window;
        false
    };
    minimized
}

#[derive(Clone, Copy, Debug)]
enum Put {
    Away,
    Back,
}

#[cfg(windows)]
fn set(window: &Window, put: Put) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SW_HIDE, SW_RESTORE, SW_SHOWNA, ShowWindowAsync,
    };
    let Some(hwnd) = native::handle_of(window) else {
        return;
    };
    let how = match put {
        Put::Away => SW_HIDE,
        Put::Back if is_minimized(window) => SW_RESTORE,
        // Without taking the keyboard: who shows it decides that.
        Put::Back => SW_SHOWNA,
    };
    // Async: Windows sends the window messages about it, which must not arrive inside gpui's own update.
    // SAFETY: the app's own window, alive while gpui lends it.
    unsafe { ShowWindowAsync(hwnd, how) };
}

#[cfg(not(windows))]
fn set(_: &Window, put: Put) {
    tracing::warn!(target: TARGET, ?put, "only Windows can hide the window");
}
