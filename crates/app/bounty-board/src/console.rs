/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:01.896178
+ Revised: 	2026/12/21 14:48:09.477857
*/

//! Quits asked from the console: Ctrl+C and Ctrl+Break ask the window to quit, as the tray's Quit does; the
//! console closed, the user signing out or Windows shutting down also wait for the shutdown steps, since Windows
//! ends the process as soon as the handler returns. Only a development build has a console (`main.rs`); a release
//! build hears of sign-out and shutdown through its window (`bounty-board-ui-workspace`'s `session_end`).

use crate::shutdown::Shutdown;
use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

/// Less than the five seconds Windows gives a console handler before it ends the process.
const CLOSE_WAIT: Duration = Duration::from_secs(4);

/// What a console event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Ctrl+C or Ctrl+Break: quit the usual way.
    Interrupt,
    /// The console closed, a sign-out or a shutdown: quit, and only return once the steps have run.
    Ending,
    Other,
}

/// The console event Windows numbered `code` (`CTRL_*_EVENT`).
pub fn event(code: u32) -> Event {
    match code {
        0 | 1 => Event::Interrupt,
        2 | 5 | 6 => Event::Ending,
        _ => Event::Other,
    }
}

/// Why each console event quits, as the log says it.
pub fn reason(code: u32) -> &'static str {
    match code {
        0 => "Ctrl+C",
        1 => "Ctrl+Break",
        2 => "the console was closed",
        5 => "the user signed out",
        6 => "Windows is shutting down",
        _ => "a console event",
    }
}

struct Wiring {
    quit: async_channel::Sender<&'static str>,
    shutdown: Arc<Shutdown>,
}

static WIRING: OnceLock<Wiring> = OnceLock::new();

/// Turn console events into quit requests on `quit`.
pub fn watch(quit: async_channel::Sender<&'static str>, shutdown: Arc<Shutdown>) {
    if WIRING.set(Wiring { quit, shutdown }).is_err() {
        tracing::warn!(target: "bounty_board::exit", "console events were already watched");
        return;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
        // SAFETY: a handler of this module that lives as long as the process.
        if unsafe { SetConsoleCtrlHandler(Some(handler), 1) } == 0 {
            let error = std::io::Error::last_os_error();
            tracing::warn!(target: "bounty_board::exit", %error, "console events are not watched");
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn handler(code: u32) -> windows_sys::core::BOOL {
    i32::from(handle(code))
}

/// Act on a console event; whether it was handled.
fn handle(code: u32) -> bool {
    WIRING.get().is_some_and(|wiring| handle_with(wiring, code))
}

/// Act on a console event with `wiring`; whether it was handled.
fn handle_with(wiring: &Wiring, code: u32) -> bool {
    let kind = event(code);
    if kind == Event::Other {
        return false;
    }
    let reason = reason(code);
    tracing::info!(target: "bounty_board::exit", "{reason}: quitting");
    if wiring.quit.try_send(reason).is_err() {
        tracing::debug!(target: "bounty_board::exit", reason, "the window was already quitting");
    }
    if kind == Event::Ending {
        wiring.shutdown.run(reason, CLOSE_WAIT);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{Event, Wiring, event, handle, handle_with, reason, watch};
    use crate::shutdown::Shutdown;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    #[test]
    fn lifecycle_ctrl_c_asks_the_window_to_quit_and_a_closing_console_waits_for_the_steps() {
        let (quit, requests) = async_channel::unbounded();
        let shutdown = Arc::new(Shutdown::new());
        let ran = Arc::new(AtomicBool::new(false));
        let step_ran = ran.clone();
        shutdown.add("step", move || {
            step_ran.store(true, Ordering::SeqCst);
            Ok(())
        });
        watch(quit, shutdown.clone());
        assert!(handle(0), "Ctrl+C is handled");
        assert_eq!(requests.try_recv(), Ok("Ctrl+C"));
        assert!(
            !ran.load(Ordering::SeqCst),
            "the window runs the steps as it quits"
        );
        assert!(handle(2), "the console closing is handled");
        assert_eq!(requests.try_recv(), Ok("the console was closed"));
        assert!(
            ran.load(Ordering::SeqCst),
            "and the steps ran before the handler returned"
        );
        assert!(!handle(3), "other events are left to Windows");
    }

    /// Only Ctrl+C was handled: Ctrl+Break or closing the console ended the app without its clean-up.
    #[test]
    fn regression_stop_signals_quit_the_app_like_the_tray_does() {
        let (quit, requests) = async_channel::unbounded();
        let (handled, log) = bounty_board_core::log_capture::logs_at(tracing::Level::INFO, || {
            handle_with(
                &Wiring {
                    quit,
                    shutdown: Arc::new(Shutdown::new()),
                },
                1,
            )
        });
        assert!(handled);
        assert_eq!(
            requests.try_recv(),
            Ok("Ctrl+Break"),
            "a quit, as the tray's Quit asks"
        );
        assert!(log.contains("Ctrl+Break: quitting"), "{log}");
    }

    #[test]
    fn lifecycle_every_console_way_out_is_a_quit() {
        assert_eq!(event(0), Event::Interrupt);
        assert_eq!(event(1), Event::Interrupt);
        for ending in [2, 5, 6] {
            assert_eq!(event(ending), Event::Ending, "{}", reason(ending));
        }
        assert_eq!(event(3), Event::Other);
    }
}
