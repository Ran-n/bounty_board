/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.028139
+ Revised: 	2026/12/16 03:56:13.821192
*/

//! What the window's own process drives: the browser engine (`wry` on WebView2 in the app, a fake in the tests), a
//! window of it, and the signals between the window and the thread that works in it.

use bounty_board_core::stop::StopSignal;
use bounty_board_entries::Area;
use serde_json::Value;
use std::path::PathBuf;

/// A window of the browser engine, driven from the worker thread.
pub trait View: Send + Sync {
    /// The script's value; `null` while it can't run (pages throw while navigating).
    fn evaluate(&self, script: &str) -> Value;

    /// Deletes every cookie of the window's profile.
    fn clear_cookies(&self);

    fn load_url(&self, url: &str);

    /// Closes the window.
    fn destroy(&self);
}

/// Why the window can't be shown: the engine is missing or failed (its kind and its words).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{kind}: {message}")]
pub struct EngineError {
    pub kind: String,
    pub message: String,
}

impl EngineError {
    pub fn new(kind: impl Into<String>, message: impl ToString) -> Self {
        Self {
            kind: kind.into(),
            message: message.to_string(),
        }
    }
}

/// How the window is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Showing {
    /// On screen, as the user sees it.
    #[default]
    Shown,
    /// Shown, but cloaked: composed and working, never on screen (the tests).
    Cloaked,
    /// Never shown (the page reader).
    Hidden,
}

/// The window to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSpec {
    pub title: String,
    /// The first page, as HTML.
    pub html: Option<String>,
    /// The first page, as an address.
    pub url: Option<String>,
    /// Where on the desktop: left, top, width, height.
    pub area: Area,
    /// No border or title bar of the system's: the page draws its own.
    pub frameless: bool,
    pub showing: Showing,
    pub background: String,
    /// The engine's profile folder.
    pub storage: PathBuf,
    /// A script run on every page once it has loaded.
    pub on_load: Option<String>,
    /// Every request off this computer is refused (the tests: nothing reaches a live site).
    pub local_only: bool,
}

/// The signals between the window and its worker.
#[derive(Debug, Clone, Default)]
pub struct Flags {
    /// Set once the window is gone.
    pub closed: StopSignal,
    /// Set once the window was asked to close (its close button, Alt+F4, the taskbar), or is gone.
    pub asked: StopSignal,
}

impl Flags {
    /// The title bar's close button: the worker clears the session, then closes the window.
    pub fn close_button(&self) {
        self.asked.set();
    }

    /// The window's closing event: the first try to close only asks (and is refused), so the worker clears the
    /// session before the window goes; the worker's own close, which follows, passes.
    pub fn closing(&self) -> bool {
        if self.asked.is_set() {
            return true;
        }
        self.asked.set();
        false
    }

    /// The window is gone: wakes the worker at once.
    pub fn gone(&self) {
        self.closed.set();
        self.asked.set();
    }

    /// Closes the window from the worker: marked as asked for, so [`Flags::closing`] lets it through.
    pub fn leave(&self, view: &dyn View) {
        self.asked.set();
        view.destroy();
    }
}

/// The work done in the window on a thread of its own, once it is open.
pub type Work = Box<dyn FnOnce(&dyn View) + Send>;

/// Port: the browser engine.
pub trait Engine {
    /// The monitors, each as a desktop area.
    fn screens(&self) -> Vec<Area>;

    /// Opens the window, runs `work` in it on a thread of its own, and returns once the window is gone.
    fn start(&self, window: &WindowSpec, flags: &Flags, work: Work) -> Result<(), EngineError>;
}
