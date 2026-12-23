/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:21.624497
+ Revised: 	2026/12/15 20:24:21.624497
*/

//! Ports: the saved players and who is going to which tournament, as repositories of the shared transaction
//! (`bounty_board_core::store::UnitOfWork`).

use crate::player::Player;
use bounty_board_core::store::StoreError;
use std::collections::{BTreeMap, BTreeSet};

/// The saved players.
pub trait PlayerStore {
    /// Every player, in the order they were added.
    fn all(&mut self) -> Result<Vec<Player>, StoreError>;

    /// Adds `player` (no `id`) or updates the stored one (its `id`); returns it with its `id`. Updating a player
    /// no longer stored is [`StoreError::Missing`].
    fn save(&mut self, player: &Player) -> Result<Player, StoreError>;

    /// Deletes the player and their attendance; nothing happens when there is none.
    fn delete(&mut self, player_id: i64) -> Result<(), StoreError>;
}

/// Who is going to which tournament.
pub trait AttendanceStore {
    /// The IDs of the players going, per tournament (only tournaments someone is going to).
    fn all(&mut self) -> Result<BTreeMap<i64, BTreeSet<i64>>, StoreError>;

    /// Marks the player as going to the tournament, or not.
    fn set(&mut self, regional_id: i64, player_id: i64, going: Going) -> Result<(), StoreError>;
}

/// Whether a player is going to a tournament.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Going {
    Yes,
    No,
}

impl From<bool> for Going {
    fn from(going: bool) -> Self {
        if going { Self::Yes } else { Self::No }
    }
}

/// A unit of work with the players (Python's `uow.players`).
pub trait Players {
    fn players(&mut self) -> &mut dyn PlayerStore;
}

/// A unit of work with the attendance (Python's `uow.attendance`).
pub trait Attendance {
    fn attendance(&mut self) -> &mut dyn AttendanceStore;
}
