/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.949574
+ Revised: 	2026/12/21 14:16:46.926304
*/

//! The palette the window is drawn in now. `Workspace` sets it, from the setting and the system's appearance; every
//! view reads it as it draws and keeps no colour, so a new theme is right on the next frame.

use super::{Brightness, Palette, catalogue};
use gpui::{App, Global};
use std::sync::{Mutex, PoisonError};

struct Active(&'static Palette);

/// The palette last activated, for what is drawn outside the window's thread (the TCG+ window's title bar).
static SHOWN: Shown = Shown::new();

/// A palette any thread may read.
pub(super) struct Shown(Mutex<Option<&'static Palette>>);

impl Shown {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    pub(super) fn set(&self, palette: &'static Palette) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(palette);
    }

    /// The palette set last, or Gruvbox's dark one.
    pub(super) fn get(&self) -> &'static Palette {
        let shown = *self.0.lock().unwrap_or_else(PoisonError::into_inner);
        shown.unwrap_or(&catalogue::GRUVBOX_DARK)
    }
}

impl Global for Active {}

/// The palette in use; Gruvbox's dark one until [`activate`] has chosen.
pub fn active(cx: &App) -> &'static Palette {
    cx.try_global::<Active>()
        .map_or(&catalogue::GRUVBOX_DARK, |active| active.0)
}

/// Draw every window in the theme `id` names, as the system's look asks for it.
pub fn activate(id: &str, system: Brightness, cx: &mut App) {
    match catalogue::get(id).resolve(system) {
        Ok(palette) => {
            SHOWN.set(palette);
            cx.set_global(Active(palette));
            cx.refresh_windows();
        }
        Err(error) => {
            tracing::error!(target: "bounty_board::window", %error, "the theme can't be drawn");
        }
    }
}

/// The palette the window was last drawn in, read from any thread; Gruvbox's dark one until [`activate`] has chosen.
pub fn shown() -> &'static Palette {
    SHOWN.get()
}
