/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.672033
+ Revised: 	2026/12/20 15:43:35.637841
*/

//! The Players tab: the people you register for tournaments, one card each. A card has who they are (initials, name,
//! username and player ID), their TCG+ account, two rows of details (each with a copy button at its end, saved when it
//! is left or Enter is pressed), where they get the alerts about their own events, and the rules that enter them in
//! store events by themselves.
//!
//! - [`PlayersTab`]: the tab and its state (`tab`), read in `reading`. What is done on a card is in `roster` (adding
//!   and deleting players), `saving` (the fields), `account` and `token` (TCG+), `alerts` and `rules`; `view` draws it.
//! - [`Services`], [`PlayersData`]: what it needs of the model, and [`FromModel`], which is that on the use cases.
//! - [`sign_in_window_look`]: the words and colours of the TCG+ window.

mod account;
mod alerts;
mod card;
mod failure;
#[cfg(feature = "test-driver")]
mod inspect;
mod look;
mod reading;
mod roster;
mod rules;
mod saving;
mod services;
mod tab;
#[cfg(test)]
mod tests;
mod token;
mod view;

pub use look::{SignInWindowLook, sign_in_window_look};
pub use services::{FromModel, PlayersData, Services};
pub use tab::PlayersTab;

/// The log target of the tab.
const TARGET: &str = "bounty_board::players";
