/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.903180
+ Revised: 	2026/12/23 15:00:21.966249
*/

//! Check runs: when the site was last checked and how it went (Python's `SqlRunLog`).

use super::{change_one, rows, run};
use crate::Work;
use crate::time::Utc;
use bounty_board_core::store::{RunLog, RunOutcome, RunRecord, StoreError};
use jiff::Timestamp;
use rusqlite::{Connection, params};

const RUN: &str = "SELECT id, started_at, finished_at, ok, pages_found, regionals_found, alerts, error, \
     store_events_found FROM check_run";

impl RunLog for Work {
    fn start(&mut self, now: Timestamp) -> Result<i64, StoreError> {
        let connection = self.writing()?;
        // Made while the PC's clock was ahead: left there, a run would stay the last one until that time came.
        run(
            connection,
            "UPDATE check_run SET started_at = ?1 WHERE started_at > ?1",
            [Utc(now)],
        )?;
        run(
            connection,
            "INSERT INTO check_run (started_at, pages_found, regionals_found, alerts, error, store_events_found) \
             VALUES (?1, 0, 0, 0, '', 0)",
            [Utc(now)],
        )
        .map(|_| connection.last_insert_rowid())
    }

    fn finish(
        &mut self,
        run_id: i64,
        outcome: &RunOutcome,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let o = outcome;
        change_one(
            self.writing()?,
            "UPDATE check_run SET finished_at = ?1, ok = ?2, pages_found = ?3, regionals_found = ?4, alerts = ?5, \
             error = ?6, store_events_found = ?7 WHERE id = ?8",
            params![
                Utc(now),
                o.ok,
                o.pages_found,
                o.regionals_found,
                o.alerts,
                o.error,
                o.store_events_found,
                run_id
            ],
            || format!("check run {run_id}"),
        )
    }

    fn last(&mut self) -> Result<Option<RunRecord>, StoreError> {
        first(self.reading(), "WHERE finished_at IS NOT NULL")
    }

    fn last_successful(&mut self) -> Result<Option<RunRecord>, StoreError> {
        first(self.reading(), "WHERE ok IS 1")
    }
}

/// The latest run `filter` keeps, by start.
fn first(connection: &Connection, filter: &str) -> Result<Option<RunRecord>, StoreError> {
    let sql = format!("{RUN} {filter} ORDER BY started_at DESC, id DESC LIMIT 1");
    let found = rows(connection, &sql, [], |row| {
        let ok: Option<bool> = row.get(3)?;
        let outcome = match ok {
            None => None,
            Some(ok) => Some(RunOutcome {
                ok,
                pages_found: row.get(4)?,
                regionals_found: row.get(5)?,
                alerts: row.get(6)?,
                error: row.get(7)?,
                store_events_found: row.get(8)?,
            }),
        };
        Ok(RunRecord {
            id: row.get(0)?,
            started_at: row.get::<_, Utc>(1)?.0,
            finished_at: row.get::<_, Option<Utc>>(2)?.map(|at| at.0),
            outcome,
        })
    })?;
    Ok(found.into_iter().next())
}
