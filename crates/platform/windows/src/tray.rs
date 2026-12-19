/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.105981
+ Revised: 	2026/12/15 20:49:54.105981
*/

//! The notification-area icon with Open / Check now / Quit, on a thread of its own (`adapters/windows/tray.py`).
//!
//! The menu is built once with the labels of the language in use, so [`TrayIcon::relabel`] must be called after
//! a language change for it to follow. Clicking the icon is Open, the menu's default item.
//!
//! The icon itself is a [`TrayBackend`]: the real one ([`SystemTray`]) runs Windows' message loop for `tray-icon`
//! on the tray's thread; the tests use a fake.

#[cfg(windows)]
pub(crate) mod win;

#[cfg(windows)]
pub use win::SystemTray;

use bounty_board_i18n::t;
use std::{
    sync::{Arc, Mutex, PoisonError},
    thread::JoinHandle,
    time::{Duration, Instant},
};

const TARGET: &str = "bounty_board::tray";
/// The tray's thread.
pub const THREAD: &str = "bounty-board-tray";
/// How long [`TrayIcon::stop`] waits for the tray's thread to end.
pub const STOP_WAIT: Duration = Duration::from_secs(5);
/// The tooltip.
pub const TITLE: &str = "Bounty Board";

type Handler = Arc<dyn Fn() + Send + Sync>;

/// One entry of the menu.
#[derive(Clone)]
pub struct MenuEntry {
    /// Its id, as the backend reports a click on it.
    pub id: &'static str,
    /// The key of its words.
    pub key: &'static str,
    /// Whether a click on the icon itself does it.
    pub default: bool,
    handler: Handler,
}

impl MenuEntry {
    /// Its label in the language in use.
    pub fn label(&self) -> String {
        t(self.key)
    }
}

/// The menu: Open (the default), Check now, then a separator and Quit.
#[derive(Clone)]
pub struct TrayMenu {
    pub entries: Vec<MenuEntry>,
}

impl TrayMenu {
    pub fn new(on_open: Handler, on_check: Handler, on_quit: Handler) -> Self {
        let entry = |id, key, default, handler| MenuEntry {
            id,
            key,
            default,
            handler,
        };
        Self {
            entries: vec![
                entry("open", "tray.open", true, on_open),
                entry("check", "tray.check", false, on_check),
                entry("quit", "tray.quit", false, on_quit),
            ],
        }
    }

    /// The labels in the language in use, by id.
    pub fn labels(&self) -> Vec<(&'static str, String)> {
        self.entries
            .iter()
            .map(|entry| (entry.id, entry.label()))
            .collect()
    }

    /// Does the entry `id`; whether there is one.
    pub fn activate(&self, id: &str) -> bool {
        let entry = self.entries.iter().find(|entry| entry.id == id);
        entry.inspect(|entry| (entry.handler)()).is_some()
    }

    /// What a click on the icon does.
    pub fn activate_default(&self) {
        if let Some(entry) = self.entries.iter().find(|entry| entry.default) {
            (entry.handler)();
        }
    }

    /// Whether the separator goes before `id` (Quit stands apart).
    pub fn separated(id: &str) -> bool {
        id == "quit"
    }
}

/// What shows the icon: [`run`](Self::run) blocks the tray's thread until [`stop`](Self::stop).
pub trait TrayBackend: Send + Sync {
    /// Shows the icon with `menu` and runs until stopped.
    fn run(&self, menu: TrayMenu);
    /// Puts the menu's labels in the language in use.
    fn relabel(&self);
    /// Ends [`run`](Self::run); before it started, it ends as soon as it does.
    fn stop(&self);
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The tray icon and its thread.
pub struct TrayIcon {
    menu: TrayMenu,
    backend: Arc<dyn TrayBackend>,
    thread: Mutex<Option<JoinHandle<()>>>,
    stop_wait: Duration,
}

impl TrayIcon {
    pub fn new(menu: TrayMenu, backend: Arc<dyn TrayBackend>) -> Self {
        Self {
            menu,
            backend,
            thread: Mutex::new(None),
            stop_wait: STOP_WAIT,
        }
    }

    /// The same, waiting `wait` rather than [`STOP_WAIT`] for the thread to end (tests).
    pub fn with_stop_wait(mut self, wait: Duration) -> Self {
        self.stop_wait = wait;
        self
    }

    pub fn menu(&self) -> &TrayMenu {
        &self.menu
    }

    /// Shows the icon, on its own thread.
    pub fn start(&self) -> std::io::Result<()> {
        let (backend, menu) = (self.backend.clone(), self.menu.clone());
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let handle = std::thread::Builder::new()
            .name(THREAD.to_owned())
            .spawn(move || tracing::dispatcher::with_default(&dispatch, || backend.run(menu)))?;
        *locked(&self.thread) = Some(handle);
        tracing::info!(target: TARGET, "tray icon started");
        Ok(())
    }

    /// The tray's thread, while there is one: its name, and whether it is still running.
    pub fn thread(&self) -> Option<(String, bool)> {
        locked(&self.thread).as_ref().map(|handle| {
            (
                handle.thread().name().unwrap_or_default().to_owned(),
                !handle.is_finished(),
            )
        })
    }

    /// Rebuilds the menu's labels in the language in use.
    pub fn relabel(&self) {
        self.backend.relabel();
    }

    /// Takes the icon away and waits (up to the stop wait) for its thread to end.
    pub fn stop(&self) {
        self.backend.stop();
        if let Some(handle) = locked(&self.thread).take() {
            let started = Instant::now();
            while !handle.is_finished() && started.elapsed() < self.stop_wait {
                std::thread::sleep(Duration::from_millis(5));
            }
            if !handle.is_finished() {
                tracing::error!(target: TARGET, "tray thread did not stop");
            } else if handle.join().is_err() {
                tracing::error!(target: TARGET, "the tray thread ended on a panic");
            }
        }
        tracing::info!(target: TARGET, "tray icon stopped");
    }
}
