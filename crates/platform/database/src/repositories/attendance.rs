/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.318814
+ Revised: 	2026/12/16 04:46:15.318814
*/

//! Who is going to which tournament (Python's `SqlAttendanceStore`).

use super::{rows, run};
use crate::Work;
use bounty_board_core::store::StoreError;
use bounty_board_players::ports::{AttendanceStore, Going};
use std::collections::{BTreeMap, BTreeSet};

impl AttendanceStore for Work {
    fn all(&mut self) -> Result<BTreeMap<i64, BTreeSet<i64>>, StoreError> {
        let found = rows(
            self.reading(),
            "SELECT regional_id, player_id FROM attendance",
            [],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        );
        let found = found?;
        let mut going: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        for (regional_id, player_id) in found {
            going.entry(regional_id).or_default().insert(player_id);
        }
        Ok(going)
    }

    fn set(&mut self, regional_id: i64, player_id: i64, going: Going) -> Result<(), StoreError> {
        let sql = match going {
            Going::Yes => {
                "INSERT INTO attendance (regional_id, player_id) VALUES (?1, ?2) \
                 ON CONFLICT (regional_id, player_id) DO NOTHING"
            }
            Going::No => "DELETE FROM attendance WHERE regional_id = ?1 AND player_id = ?2",
        };
        run(self.writing()?, sql, [regional_id, player_id])?;
        Ok(())
    }
}
