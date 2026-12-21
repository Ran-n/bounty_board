/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.660881
+ Revised: 	2026/12/20 22:50:23.883396
*/

//! Bounty Board's one window: where it opens, its theme, and every way it closes.
//!
//! Every quit path ends in the one `stop` the app hands in ([`Hooks::stop`]), which runs the shutdown steps
//! once whichever path comes first: the window closed, the application told to quit, the user's session ending
//! (Windows sign-out, shutdown, restart), or a quit asked from outside the window (Ctrl+C, the console closed,
//! later the tray's Quit) through [`Hooks::quit_requests`].

mod parts;
mod rail;
mod services;
mod session_end;
mod visibility;
mod window;
mod workspace;

pub use bounty_board_ui_shared::{Runner, TITLE};
pub use parts::{
    Acted, AnyLock, AnyTab, LockScreen, MakeLock, MakeParts, MapDoor, Offer, Parts, Progress,
    ShellTab, UpdateNotice, empty, lock, tab,
};
pub use rail::{icon_of, name_of};
pub use services::{FromModel, Services, ShellData, Told};
pub use window::screens;
pub use workspace::{Setup, Tray, Workspace};

use gpui::{App, AppContext, Application, AsyncApp};
use std::sync::{Arc, Mutex};
use window::{Ending, Opened};

const NO_WINDOW: &str =
    "Bounty Board couldn't open its window. Check your graphics driver and display session.";
#[cfg(not(feature = "test-driver"))]
const NO_DRIVER: &str = "This build of Bounty Board has no test driver (--test-driver).";
const TARGET: &str = "bounty_board::window";

/// Runs the shutdown steps, once, for the reason given; every later call waits for the first one to finish.
pub type Stop = Arc<dyn Fn(&'static str) + Send + Sync>;

/// How the window is opened.
#[derive(Clone, Copy, Debug)]
pub struct LaunchOptions {
    pub runner: Runner,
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
pub fn run(options: LaunchOptions, setup: Setup, hooks: Hooks) -> Result<(), String> {
    #[cfg(not(feature = "test-driver"))]
    if options.runner == Runner::TestDriver {
        return Err(NO_DRIVER.to_owned());
    }
    #[cfg(feature = "test-driver")]
    bounty_board_ui_shared::driver::hide_if_asked(options.runner);
    let failure = Arc::new(Mutex::new(None));
    let failed = failure.clone();
    Application::new().run(move |cx: &mut App| {
        if let Err(message) = open(options, setup, hooks, cx) {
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

fn open(options: LaunchOptions, setup: Setup, hooks: Hooks, cx: &mut App) -> Result<(), String> {
    cx.on_window_closed(|cx| {
        if cx.windows().is_empty() {
            tracing::info!(target: TARGET, reason = "the window was closed", "Bounty Board is quitting");
            cx.quit();
        }
    })
    .detach();
    let ending = Ending {
        stop: hooks.stop.clone(),
        quit: hooks.quit_sender.clone(),
    };
    let opened = window::open(options, setup, ending, cx);
    stop_on_quit(opened.as_ref().ok().cloned(), hooks.stop, cx);
    let opened = opened.map_err(|error| {
        tracing::error!(target: TARGET, %error, "the window couldn't be created");
        NO_WINDOW.to_owned()
    })?;
    listen_for_quit(hooks.quit_requests, cx);
    listen_for_show(hooks.show_requests, opened, options.runner, cx);
    if options.runner.takes_focus() {
        cx.activate(true);
    }
    Ok(())
}

/// Every way out ends here: what the window remembers is saved, then the shutdown steps run, which write it to disk.
fn stop_on_quit(opened: Option<Opened>, stop: Stop, cx: &mut App) {
    cx.on_app_quit(move |cx| {
        if let Some(opened) = &opened {
            opened
                .workspace
                .update(cx, |workspace, cx| workspace.leave(cx));
        }
        // Here and not in the future, which gpui waits for only a tenth of a second.
        stop("the application was told to quit");
        std::future::ready(())
    })
    .detach();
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
    opened: Opened,
    runner: Runner,
    cx: &mut App,
) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        while requests.recv().await.is_ok() {
            let workspace = opened.workspace.clone();
            let shown = cx.update_window(opened.window, |_, window, cx| {
                workspace.read(cx).bring_back(window);
                if runner.takes_focus() {
                    window.activate_window();
                }
            });
            if let Err(error) = shown {
                tracing::warn!(target: TARGET, %error, "the window couldn't be shown for a second launch");
            }
        }
    })
    .detach();
}
