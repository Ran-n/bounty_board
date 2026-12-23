/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:21.791637
+ Revised: 	2026/12/15 20:24:21.791637
*/

//! In-memory fakes of this crate's ports (`tests/fakes.py`'s part for the players), for the tests of this crate
//! and the crates above it (feature `test-support`): the players and their attendance kept as the database keeps
//! them, and a state with them for `bounty_board_events::testing::MemoryUow`.

use crate::player::Player;
use crate::ports::{Attendance, AttendanceStore, Going, PlayerStore, Players};
use bounty_board_core::store::StoreError;
use bounty_board_events::testing::MemoryWork;
use std::collections::{BTreeMap, BTreeSet};

/// The players (IDs given in order, never reused) and who is going where; deleting a player drops their
/// attendance, as the database's foreign key does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryPlayers {
    players: BTreeMap<i64, Player>,
    last_id: i64,
    going: BTreeSet<(i64, i64)>,
}

impl PlayerStore for MemoryPlayers {
    fn all(&mut self) -> Result<Vec<Player>, StoreError> {
        Ok(self.players.values().cloned().collect())
    }

    fn save(&mut self, player: &Player) -> Result<Player, StoreError> {
        let id = match player.id {
            Some(id) if self.players.contains_key(&id) => id,
            Some(id) => return Err(StoreError::Missing(format!("player {id}"))),
            None => {
                self.last_id += 1;
                self.last_id
            }
        };
        let saved = Player {
            id: Some(id),
            ..player.clone()
        };
        self.players.insert(id, saved.clone());
        Ok(saved)
    }

    fn delete(&mut self, player_id: i64) -> Result<(), StoreError> {
        self.players.remove(&player_id);
        self.going.retain(|(_, player)| *player != player_id);
        Ok(())
    }
}

impl AttendanceStore for MemoryPlayers {
    fn all(&mut self) -> Result<BTreeMap<i64, BTreeSet<i64>>, StoreError> {
        let mut going: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        for (regional, player) in &self.going {
            going.entry(*regional).or_default().insert(*player);
        }
        Ok(going)
    }

    fn set(&mut self, regional_id: i64, player_id: i64, going: Going) -> Result<(), StoreError> {
        if going == Going::Yes {
            self.going.insert((regional_id, player_id));
        } else {
            self.going.remove(&(regional_id, player_id));
        }
        Ok(())
    }
}

/// A state that holds the players and their attendance.
pub trait HasPlayers {
    fn player_store(&mut self) -> &mut MemoryPlayers;
}

impl<S: HasPlayers> Players for MemoryWork<S> {
    fn players(&mut self) -> &mut dyn PlayerStore {
        self.state.player_store()
    }
}

impl<S: HasPlayers> Attendance for MemoryWork<S> {
    fn attendance(&mut self) -> &mut dyn AttendanceStore {
        self.state.player_store()
    }
}

/// The players and their attendance, what this crate's use case needs.
#[derive(Debug, Clone, Default)]
pub struct PlayersState {
    pub players: MemoryPlayers,
}

impl HasPlayers for PlayersState {
    fn player_store(&mut self) -> &mut MemoryPlayers {
        &mut self.players
    }
}
