/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.955581
+ Revised: 	2026/12/16 04:46:15.955581
*/

//! How many rows the app holds, for the diagnostics report: one count per table (Python's `SqlStatsStore`).

use super::value;
use crate::Work;
use bounty_board_core::store::{DataCounts, StatsStore, StoreError};

impl StatsStore for Work {
    fn counts(&mut self) -> Result<DataCounts, StoreError> {
        let connection = self.reading();
        let count = |sql: &str| value::<i64>(connection, sql, []);
        Ok(DataCounts {
            tournaments: count("SELECT count(*) FROM regional")?,
            store_events: count("SELECT count(*) FROM store_event")?,
            products: count("SELECT count(*) FROM product")?,
            players: count("SELECT count(*) FROM player")?,
            unread_alerts: count("SELECT count(*) FROM notification WHERE read_at IS NULL")?,
        })
    }
}
