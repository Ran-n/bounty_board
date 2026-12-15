/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.697803
+ Revised: 	2026/12/15 10:34:29.879159
*/

//! The end of the user's session (Windows sign-out, shutdown, restart): Bounty Board runs its shutdown steps
//! before answering, since Windows ends the process as soon as it has answered, then asks the window to quit.
//!
//! gpui passes neither of Windows' two session messages on, so the window's procedure is wrapped in one that
//! answers them and hands everything else through (as Orin does). Nothing holds the session back: Bounty Board
//! has no unsaved edits to ask about.

#[cfg(windows)]
mod windows;

use crate::Stop;
use gpui::Window;

/// What the session's end does: the steps here and now, then a quit request the window acts on.
pub(crate) struct SessionEnd {
    stop: Stop,
    quit: async_channel::Sender<&'static str>,
}

impl SessionEnd {
    fn end(&self) {
        const REASON: &str = "the session ended";
        (self.stop)(REASON);
        if self.quit.try_send(REASON).is_err() {
            tracing::debug!(target: "bounty_board::exit", "the window was already quitting");
        }
    }
}

/// Watch `window` for the end of the session.
pub fn watch(window: &Window, stop: Stop, quit: async_channel::Sender<&'static str>) {
    let session_end = SessionEnd { stop, quit };
    #[cfg(windows)]
    if let Err(error) = windows::watch_window(window, session_end) {
        tracing::error!(target: "bounty_board::exit", error, "the session's end is not watched");
    }
    #[cfg(not(windows))]
    {
        let _ = (window, session_end);
    }
}
