/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.193159
+ Revised: 	2026/12/20 15:21:37.594119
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
//! - [`card`], [`country_search`], [`rule_places`]: what a player's card in the window says and offers.

pub mod card;
pub mod country_search;
pub mod fields;
pub mod player;
pub mod ports;
pub mod rule_places;
pub mod saved;
pub mod validation;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use card::{CardWidth, FIELD_ROWS, field_hint, same_email};
pub use country_search::CountrySearch;
pub use fields::{ALERT_SWITCHES, EDITABLE_FIELDS};
pub use player::{Contact, PLAYER_FIELDS, Player, UnsavedPlayer, player_field_label};
pub use ports::{Attendance, AttendanceStore, Going, PlayerStore, Players};
pub use rule_places::{RulePlace, rule_places};
pub use saved::{PlayerError, SavedPlayers};
pub use validation::{field_error, field_error_in};

/// The log target of this crate.
const TARGET: &str = "bounty_board::players";
