/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.553540
+ Revised: 	2026/12/22 16:02:36.832142
*/

//! The licence screen, shown in place of the tabs until the app is licensed: the key field, what the licence server
//! said in the app's own words, a Check now button when the saved licence needs confirming online, the licence
//! server's page on how to get a key, and who to ask for help. The licence as the Settings tab shows it is in
//! `ui/settings`; the words of both are `model/licence`'s.

mod screen;
mod services;

pub use screen::{LicenceScreen, Licensed};
pub use services::{FromModel, LicenceData, OpenLink, Services, Told, apply_page};

/// The log target of this crate.
const TARGET: &str = "bounty_board::window";

#[cfg(test)]
mod tests;
