/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.553540
+ Revised: 	2026/12/20 16:16:03.936785
*/

//! The licence screen, shown in place of the tabs until the app is licensed: the key field, what the licence server
//! said in the app's own words, a Check now button when the saved licence needs confirming online, and who to ask for
//! help. The licence as the Settings tab shows it is in `ui/settings`; the words of both are `model/licence`'s.

mod screen;
mod services;

pub use screen::{LicenceScreen, Licensed};
pub use services::{FromModel, LicenceData, Services, Told};

/// The log target of this crate.
const TARGET: &str = "bounty_board::window";

#[cfg(test)]
mod tests;
