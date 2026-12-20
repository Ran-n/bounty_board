/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.949574
+ Revised: 	2026/12/20 02:48:14.949574
*/

//! The palette the window is drawn in now. `Workspace` sets it, from the setting and the system's appearance; every
//! view reads it as it draws and keeps no colour, so a new theme is right on the next frame.

use super::{Brightness, Palette, catalogue};
use gpui::{App, Global};

struct Active(&'static Palette);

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
            cx.set_global(Active(palette));
            cx.refresh_windows();
        }
        Err(error) => {
            tracing::error!(target: "bounty_board::window", %error, "the theme can't be drawn");
        }
    }
}
