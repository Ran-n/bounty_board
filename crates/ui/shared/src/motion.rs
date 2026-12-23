/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.445797
+ Revised: 	2026/12/20 02:48:13.445797
*/

//! Whether things may move: carets blink, spinners turn and messages leave by themselves only where they may.

use gpui::App;

/// True when nothing may move: the UI tests drive the window (a capture never settles while something moves), or
/// the user asked Windows for no animations (Settings, Accessibility, Visual effects).
pub fn still(cx: &App) -> bool {
    is_driven(cx) || !system_animates()
}

/// Whether the UI tests drive the window.
#[cfg(feature = "test-driver")]
pub(crate) fn is_driven(cx: &App) -> bool {
    crate::driver::given::is_driven(cx)
}

#[cfg(not(feature = "test-driver"))]
pub(crate) fn is_driven(_: &App) -> bool {
    false
}

#[cfg(windows)]
fn system_animates() -> bool {
    use windows_sys::Win32::{
        Foundation::{FALSE, TRUE},
        UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW},
    };
    let mut animations = TRUE;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL through the pointer, which outlives the call.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&raw mut animations).cast(),
            0,
        )
    };
    if read == FALSE {
        tracing::debug!(target: "bounty_board::window", "Windows didn't say whether to animate; it does");
        return true;
    }
    animations != FALSE
}

#[cfg(not(windows))]
fn system_animates() -> bool {
    true
}
