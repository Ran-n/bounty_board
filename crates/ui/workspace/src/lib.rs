/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.660881
+ Revised: 	2026/12/22 16:02:37.240963
*/

//! Bounty Board's one window: where it opens, its theme, and every way it closes.
//!
//! Every quit path ends in the one `stop` the app hands in ([`Hooks::stop`]), which runs the shutdown steps
//! once whichever path comes first: the window closed, the application told to quit, the user's session ending
//! (Windows sign-out, shutdown, restart), or a quit asked from outside the window (Ctrl+C, the console closed,
//! later the tray's Quit) through [`Hooks::quit_requests`].

mod parts;
mod placing;
mod rail;
mod services;
mod session_end;
mod visibility;
mod window;
mod workspace;

pub use bounty_board_ui_shared::{Runner, TITLE};
pub use parts::{
    Acted, AnyLock, AnyTab, LockDoors, LockScreen, MakeLock, MakeParts, MapDoor, Offer, OnOpen,
    Parts, Progress, ShellTab, UpdateNotice, empty, lock, lock_with, tab,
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
    pub opening: Opening,
}

/// Whether the window comes on the screen as it opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Opening {
    #[default]
    Shown,
    /// Out of sight, its tray icon alone shown (start at logon): unless it can't be found again there, or the app isn't
    /// licensed and the licence screen has to say why nothing is watched.
    InTray,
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
    tell_of_gpui_test_support(cx);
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
    if !hooks.quit_requests.is_empty() {
        // The tray's Quit in the first moments: heard now that there is a window to close.
        tracing::info!(target: TARGET, "quit asked before the window opened");
    }
    listen_for_quit(hooks.quit_requests, opened.clone(), cx);
    let opened_hidden = opened.hidden;
    listen_for_show(hooks.show_requests, opened, cx);
    if options.runner.takes_focus() && !opened_hidden {
        cx.activate(true);
    }
    Ok(())
}

/// Every way out ends here: what the window remembers is saved, then the shutdown steps run, which write it to disk.
fn stop_on_quit(opened: Option<Opened>, stop: Stop, cx: &mut App) {
    cx.on_app_quit(move |cx| {
        tracing::info!(target: TARGET, "quit requested");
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

/// A quit asked from outside the window. gpui quits only once the window's loop has nothing left to do, so the window is
/// told at once that it is going: an Open queued behind the Quit finds it leaving and shows nothing.
fn listen_for_quit(requests: async_channel::Receiver<&'static str>, opened: Opened, cx: &mut App) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Ok(reason) = requests.recv().await {
            tracing::info!(target: TARGET, reason, "Bounty Board is quitting");
            let quit = cx.update(|cx| {
                opened
                    .workspace
                    .update(cx, |workspace, cx| workspace.leave(cx));
                cx.quit();
            });
            if let Err(error) = quit {
                tracing::debug!(target: TARGET, %error, "the application had already ended");
            }
        }
    })
    .detach();
}

/// gpui built with its test support (a `cargo test` of the whole workspace turns it on for the app's executable too)
/// waits for no quit hook on a real window and logs that they timed out at every quit: the app's tests are run in a
/// cargo run of their own (docs/development.md).
fn tell_of_gpui_test_support(cx: &App) {
    let waits = cx
        .background_executor()
        .block_with_timeout(std::time::Duration::from_secs(1), async {});
    if waits.is_err() {
        tracing::error!(
            target: TARGET,
            "this build has gpui's test support in it, which can't wait for the quit hooks: build the app on its own \
             (cargo test -p bounty-board)"
        );
    }
}

fn listen_for_show(requests: async_channel::Receiver<()>, opened: Opened, cx: &mut App) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        while requests.recv().await.is_ok() {
            let workspace = opened.workspace.clone();
            let shown = cx.update_window(opened.window, |_, window, cx| {
                workspace.update(cx, |workspace, _| workspace.bring_back(window));
            });
            if let Err(error) = shown {
                tracing::warn!(target: TARGET, %error, "the window couldn't be shown for a second launch");
            }
        }
    })
    .detach();
}
