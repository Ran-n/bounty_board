/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.660881
+ Revised: 	2026/12/15 10:34:29.837473
*/

//! Bounty Board's one window: where it opens, its theme, and every way it closes.
//!
//! Every quit path ends in the one `stop` the app hands in ([`Hooks::stop`]), which runs the shutdown steps
//! once whichever path comes first: the window closed, the application told to quit, the user's session ending
//! (Windows sign-out, shutdown, restart), or a quit asked from outside the window (Ctrl+C, the console closed,
//! later the tray's Quit) through [`Hooks::quit_requests`].

mod session_end;
mod test_window;
mod window;

pub use test_window::{Runner, SHOW_WINDOW_ENV};

use bounty_board_ui_shared::theme::Brightness;
use gpui::{App, AppContext, Application, AsyncApp};
use std::sync::{Arc, Mutex};

pub const TITLE: &str = "Bounty Board";
const NO_WINDOW: &str =
    "Bounty Board couldn't open its window. Check your graphics driver and display session.";
const TARGET: &str = "bounty_board::window";

/// Runs the shutdown steps, once, for the reason given; every later call waits for the first one to finish.
pub type Stop = Arc<dyn Fn(&'static str) + Send + Sync>;

/// How the window is opened.
#[derive(Clone, Copy, Debug)]
pub struct LaunchOptions {
    pub runner: Runner,
    /// The look a test-driver run is drawn in, whatever the system's; `None` follows the system.
    pub appearance: Option<Brightness>,
}

/// What the window is wired to.
pub struct Hooks {
    pub stop: Stop,
    /// Each message asks the window to quit, saying why (Ctrl+C, the console closed, the tray's Quit).
    pub quit_requests: async_channel::Receiver<&'static str>,
    /// Each message asks the window to show itself (a second launch).
    pub show_requests: async_channel::Receiver<()>,
    /// Where the session's end, having run the steps itself, asks the window to quit.
    pub quit_sender: async_channel::Sender<&'static str>,
}

/// Open the window and run until it quits. `Err` carries what to tell the user when the window can't open.
pub fn run(options: LaunchOptions, hooks: Hooks) -> Result<(), String> {
    test_window::hide_if_asked(options.runner);
    let failure = Arc::new(Mutex::new(None));
    let failed = failure.clone();
    Application::new().run(move |cx: &mut App| {
        if let Err(message) = open(options, hooks, cx) {
            tracing::error!(target: TARGET, "{message}");
            *failed
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(message);
            cx.quit();
        }
    });
    let failure = failure
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    failure.map_or(Ok(()), Err)
}

fn open(options: LaunchOptions, hooks: Hooks, cx: &mut App) -> Result<(), String> {
    let stop = hooks.stop.clone();
    cx.on_app_quit(move |_| {
        // Here and not in the future, which gpui waits for only a tenth of a second.
        stop("the application was told to quit");
        std::future::ready(())
    })
    .detach();
    cx.on_window_closed(|cx| {
        if cx.windows().is_empty() {
            tracing::info!(target: TARGET, reason = "the window was closed", "Bounty Board is quitting");
            cx.quit();
        }
    })
    .detach();
    let handle = window::open(options, hooks.stop.clone(), hooks.quit_sender.clone(), cx).map_err(
        |error| {
            tracing::error!(target: TARGET, %error, "the window couldn't be created");
            NO_WINDOW.to_owned()
        },
    )?;
    listen_for_quit(hooks.quit_requests, cx);
    listen_for_show(hooks.show_requests, handle, cx);
    if test_window::takes_focus(options.runner) {
        cx.activate(true);
    }
    Ok(())
}

fn listen_for_quit(requests: async_channel::Receiver<&'static str>, cx: &mut App) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Ok(reason) = requests.recv().await {
            tracing::info!(target: TARGET, reason, "Bounty Board is quitting");
            if let Err(error) = cx.update(|cx| cx.quit()) {
                tracing::debug!(target: TARGET, %error, "the application had already ended");
            }
        }
    })
    .detach();
}

fn listen_for_show(
    requests: async_channel::Receiver<()>,
    handle: gpui::AnyWindowHandle,
    cx: &mut App,
) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        while requests.recv().await.is_ok() {
            let shown = cx.update_window(handle, |_, window, _| window.activate_window());
            if let Err(error) = shown {
                tracing::warn!(target: TARGET, %error, "the window couldn't be shown for a second launch");
            }
        }
    })
    .detach();
}
