/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.193159
+ Revised: 	2026/12/15 19:24:18.184829
*/

//! Players: their fields and how each is checked, their alert switches, and attendance (the `PlayerStore` and
//! `AttendanceStore` ports).
//!
//! - [`player`]: a saved player's details, the names of its copyable and editable fields, and where its own
//!   alerts go ([`Player::contacts`]).
//! - [`validation`]: why a typed value can't be saved in a field ([`field_error`]).
//! - [`ports`]: the player and attendance repositories.
//! - [`saved`]: the use case that adds, edits field by field (validated) and deletes players, and marks who is
//!   going to which tournament ([`SavedPlayers`], Python's `Players`).

pub mod fields;
pub mod player;
pub mod ports;
pub mod saved;
pub mod validation;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use fields::{ALERT_SWITCHES, EDITABLE_FIELDS};
pub use player::{Contact, PLAYER_FIELDS, Player, UnsavedPlayer, player_field_label};
pub use ports::{Attendance, AttendanceStore, Going, PlayerStore, Players};
pub use saved::{PlayerError, SavedPlayers};
pub use validation::{field_error, field_error_in};

/// The log target of this crate.
const TARGET: &str = "bounty_board::players";
