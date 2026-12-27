/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.400641
+ Revised: 	2026/12/27 12:16:12.702560
*/

//! What every tab of Bounty Board draws with: the colour themes, the controls and fields, icons, flags, pictures and
//! messages, and the way out of the UI thread (background work, reading, settings, links, the clipboard). How a part
//! of the window is made of them is in docs/rust-port-map.md, "Phase 3: the window".

pub mod background;
pub mod cards;
pub mod clipboard;
pub mod controls;
#[cfg(feature = "test-driver")]
pub mod driver;
pub mod favourites;
pub mod fields;
pub mod flags;
#[cfg(all(windows, feature = "test-harness"))]
pub mod harness;
pub mod history;
pub mod icons;
pub mod languages;
pub mod links;
pub mod loader;
mod located;
pub mod messages;
pub mod motion;
pub mod native;
pub mod pick;
pub mod pictures;
mod root;
mod runner;
pub mod settings;
pub mod store_event;
pub mod style;
pub mod tab;
pub mod telegram_chat;
pub mod theme;
pub mod tournament;

#[cfg(test)]
mod tests;

pub use icons::{Icon, icon};
pub use loader::Loader;
pub use located::{Located, begin_frame};
pub use root::{install, root};
pub use runner::Runner;
pub use theme::{Color, Palette, Role, Theme};

/// The window's title.
pub const TITLE: &str = "Bounty Board";
