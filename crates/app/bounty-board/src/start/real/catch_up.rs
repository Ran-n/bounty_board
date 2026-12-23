/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:24:34.400890
+ Revised: 	2026/12/23 17:35:08.555118
*/

//! The start's side of catching up a copy an older updater swapped ([`UpdateInstall::catch_up`]): its own version's
//! setup, kept at an earlier start, is run before the use cases start or a window opens; while the window is open, that
//! setup is downloaded for the next start.

use crate::{
    composition::{self, Services},
    options::Start,
};
use bounty_board_settings::SettingsRepository;
use bounty_board_update::{Reopen, UpdateChecker, UpdateInstall};
use std::{sync::Arc, thread::JoinHandle};

const TARGET: &str = "bounty_board::startup";
/// The thread that asks for this version's own setup and downloads it.
pub const SETUP_THREAD: &str = "bounty-board-update-setup";

/// Runs the kept setup when there is one, which opens the app again as this run was to `start`: `true` when the start
/// ends for it, a quit asked on `quit`.
pub fn caught_up(
    services: &Services,
    start: Start,
    quit: Option<&async_channel::Sender<&'static str>>,
) -> bool {
    let reopen = match start {
        Start::Shown => Reopen::Window,
        Start::Minimized => Reopen::Tray,
    };
    let Some(quit) = quit else { return false };
    if !services.installs.catch_up(reopen) {
        return false;
    }
    composition::close(services);
    if quit.try_send("this version's own setup, run once").is_err() {
        tracing::error!(target: TARGET, "the start could not be ended for this version's own setup, which waits for it");
    }
    true
}

/// Downloads this version's own setup in the background when this copy is behind it and the user lets the app look for
/// versions by itself: that is the same question to the same sites. The thread, when one was started.
pub fn keep_own_setup(
    checker: &Arc<UpdateChecker>,
    installs: &UpdateInstall,
    settings: &dyn SettingsRepository,
) -> Option<JoinHandle<()>> {
    if !settings.current().updates.check || !installs.behind_its_setup() {
        return None;
    }
    let (checker, installs) = (Arc::clone(checker), installs.clone());
    let work = move || {
        if let Some(latest) = checker.check().latest {
            installs.keep_own_setup(&latest);
        }
    };
    std::thread::Builder::new()
        .name(SETUP_THREAD.to_owned())
        .spawn(work)
        .inspect_err(|error| {
            tracing::warn!(target: TARGET, "could not start downloading this version's own setup (tried again at the next start): {error}");
        })
        .ok()
}
