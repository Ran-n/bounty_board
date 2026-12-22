/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.844589
+ Revised: 	2026/12/22 14:28:51.329831
*/

//! The window's half of the UI tests (`harness` is the tests' half). A driven window is cloaked ([`cloak`]), answers
//! one JSON request per line of stdin with one `@@{…}` line on stdout ([`commands`]), and knows where each
//! [`Located`](crate::Located) element was last drawn ([`registry`]).
//!
//! Input is not among the commands: the tests post the window the messages Windows would (mouse, wheel, characters),
//! which go through gpui's own handling. The one exception is `key`, for shortcuts: gpui reads Ctrl, Shift and Alt
//! from the real keyboard, which a posted message can't press.

mod cloak;
mod commands;
pub(crate) mod given;
mod host;
pub(crate) mod marked;
mod personal;
mod reader;
pub(crate) mod registry;
mod show;

pub use cloak::{SHOW_WINDOW_ENV, hide_if_asked};
pub use commands::{Appearance, attach};
pub use host::{PAGE_ENV, serve};
pub use registry::place_of;
pub use show::{Show, on_show};

use gpui::{App, Window};
use serde_json::Value;

const TARGET: &str = "bounty_board::driver";

/// What a view tells the UI tests about itself: what a person would see or have done, never how it is drawn.
pub trait Inspect {
    fn inspect(&self, window: &Window, cx: &App) -> Value;
}
