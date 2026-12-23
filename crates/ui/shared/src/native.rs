/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 13:49:57.035785
+ Revised: 	2026/12/20 15:29:49.551488
*/

//! The app's window as Windows knows it, for what gpui doesn't tell.

use bounty_board_entries::Area;
use gpui::{App, Window};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::{GetWindowRect, IsIconic},
};

#[cfg(windows)]
const TARGET: &str = "bounty_board::window";

/// What Windows knows the window by; `None` (logged) when gpui gives none.
#[cfg(windows)]
pub fn handle_of(window: &Window) -> Option<HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).map(|handle| handle.as_raw());
    if let Ok(RawWindowHandle::Win32(handle)) = handle {
        return Some(handle.hwnd.get() as HWND);
    }
    tracing::error!(target: TARGET, "the window has no handle to ask Windows about it by");
    None
}

/// Where the app's window is, its frame included, to open a window of the app's own over it (the sign-in window):
/// in screen pixels, on whichever screen, which gpui's own `bounds` are not. `None` while it has no place of its own
/// (it is minimized) or Windows doesn't say (logged).
#[cfg(windows)]
pub fn app_area(window: &Window) -> Option<Area> {
    let handle = handle_of(window)?;
    // SAFETY: the app's own window, alive while gpui lends it.
    if unsafe { IsIconic(handle) } != 0 {
        return None;
    }
    let mut place = RECT::default();
    // SAFETY: as above, and a rectangle that outlives the call.
    if unsafe { GetWindowRect(handle, &raw mut place) } == 0 {
        let error = std::io::Error::last_os_error();
        tracing::warn!(target: TARGET, %error, "Windows doesn't say where the window is");
        return None;
    }
    let (width, height) = (place.right - place.left, place.bottom - place.top);
    Some(Area::new(place.left, place.top, width, height))
}

/// Where a window of gpui's own making is said to be, in the tests that have no real one.
#[cfg(feature = "test-driver")]
pub struct MadeUpPlace(pub Option<Area>);

#[cfg(feature = "test-driver")]
impl gpui::Global for MadeUpPlace {}

/// [`app_area`] of the window `handle` names, for work that ended and has no window at hand.
pub fn area_of(handle: gpui::AnyWindowHandle, cx: &mut App) -> Option<Area> {
    #[cfg(feature = "test-driver")]
    if let Some(made_up) = cx.try_global::<MadeUpPlace>() {
        return made_up.0;
    }
    let asked = handle.update(cx, |_, window, _| app_area(window));
    asked.unwrap_or_else(|error| {
        tracing::warn!(target: "bounty_board::window", "the window can't say where it is: {error:#}");
        None
    })
}

/// Only Windows is asked where the window is.
#[cfg(not(windows))]
pub fn app_area(_: &Window) -> Option<Area> {
    None
}
