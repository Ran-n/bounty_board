/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.813332
+ Revised: 	2026/12/20 16:16:03.537197
*/

//! The Settings tab: every preference, edited in place, the updates and the About section, with the Credits page.
//! [`UpdateActions`] is what the header's notice of a new version shares with the Updates section.

mod credits;
mod kept;
mod layout;
mod sections;
mod services;
mod tab;
mod update_actions;

pub use services::{Folders, FromModel, Secret, Services, SettingsData};
pub use tab::SettingsTab;
pub use update_actions::{Quit, UpdateActions};

/// The log target of this crate.
const TARGET: &str = "bounty_board::window";

#[cfg(test)]
mod tests;
