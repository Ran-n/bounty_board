/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.377800
+ Revised: 	2026/12/16 04:46:15.377800
*/

//! Players armed to be entered in store events the moment registration opens (Python's `SqlAutoEntryStore`).

use super::{exec, rows};
use crate::Work;
use crate::time::Utc;
use bounty_board_core::store::StoreError;
use bounty_board_entries::auto_entries::Armed;
use bounty_board_entries::ports::AutoEntryStore;
use jiff::Timestamp;
use rusqlite::params;

impl AutoEntryStore for Work {
    fn armed(&mut self) -> Result<Vec<Armed>, StoreError> {
        rows(
            self.reading(),
            "SELECT player_id, store_event_id, armed_at FROM auto_entry \
             ORDER BY armed_at, player_id, store_event_id",
            [],
            |row| {
                Ok(Armed {
                    player_id: row.get(0)?,
                    event_id: row.get(1)?,
                    armed_at: row.get::<_, Utc>(2)?.0,
                })
            },
        )
    }

    fn arm(&mut self, player_id: i64, event_id: i64, at: Timestamp) -> Result<(), StoreError> {
        exec(
            self.writing()?,
            "INSERT INTO auto_entry (player_id, store_event_id, armed_at) VALUES (?1, ?2, ?3) \
             ON CONFLICT (player_id, store_event_id) DO NOTHING",
            params![player_id, event_id, Utc(at)],
        )
    }

    fn disarm(&mut self, player_id: i64, event_id: i64) -> Result<(), StoreError> {
        exec(
            self.writing()?,
            "DELETE FROM auto_entry WHERE player_id = ?1 AND store_event_id = ?2",
            [player_id, event_id],
        )
    }
}
