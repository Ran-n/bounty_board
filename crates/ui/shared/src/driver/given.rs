/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:11.873530
+ Revised: 	2026/12/20 02:48:22.860987
*/

//! What a driven window was told to hand to the rest of the PC, kept instead of done: the user's clipboard, browser
//! and file dialogs are never touched by a test. The test reads it in the state, and says beforehand which file a
//! dialog "picks".

use gpui::{App, Global};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Default)]
pub(crate) struct Given {
    pub(crate) clipboard: Option<String>,
    /// The links handed to the system's browser, in order.
    pub(crate) links: Vec<String>,
    /// What the next file dialog answers; `None` cancels it.
    pub(crate) save_to: Option<PathBuf>,
    /// The name each file dialog opened with.
    pub(crate) offered: Vec<String>,
}

impl Global for Given {}

/// From now on, keep what would leave the window; before its first view is built.
pub(super) fn start(cx: &mut App) {
    cx.default_global::<Given>();
}

pub(crate) fn is_driven(cx: &App) -> bool {
    cx.has_global::<Given>()
}

pub(super) fn told(cx: &App) -> Value {
    cx.try_global::<Given>().map_or(Value::Null, |given| {
        json!({"clipboard": given.clipboard, "links": given.links, "offered": given.offered})
    })
}
