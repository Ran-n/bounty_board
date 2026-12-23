/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.177465
+ Revised: 	2026/12/16 04:46:17.513654
*/

//! The repositories, each a trait of a model crate implemented on [`crate::Work`] (one file per Python
//! repository), and the queries they share.

mod attendance;
mod auto_entries;
mod auto_entry_rules;
mod events;
mod notifications;
mod players;
mod prices;
mod prizes;
mod products;
mod runs;
mod stats;
mod store_events;
mod venues;

use crate::errors::failed;
use crate::time::Utc;
use bounty_board_core::events::FieldChange;
use bounty_board_core::store::StoreError;
use jiff::Timestamp;
use rusqlite::types::FromSql;
use rusqlite::{Connection, Params, Row};

/// A change and when it was detected.
pub(crate) type DatedChange = (Timestamp, FieldChange);

/// Every row `sql` selects, each made into a `T`.
pub(crate) fn rows<T>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
    make: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, StoreError> {
    let mut statement = connection.prepare_cached(sql).map_err(failed)?;
    let found = statement.query_map(params, make).map_err(failed)?;
    found.collect::<rusqlite::Result<_>>().map_err(failed)
}

/// The one value `sql` selects (a count, a `MAX`).
pub(crate) fn value<T: FromSql>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
) -> Result<T, StoreError> {
    let mut statement = connection.prepare_cached(sql).map_err(failed)?;
    statement
        .query_row(params, |row| row.get(0))
        .map_err(failed)
}

/// The latest time `sql` selects as its `MAX`; `None` when there is none.
pub(crate) fn latest(
    connection: &Connection,
    sql: &str,
    params: impl Params,
) -> Result<Option<Timestamp>, StoreError> {
    let found: Option<Utc> = value(connection, sql, params)?;
    Ok(found.map(|at| at.0))
}

/// Runs a statement that changes rows; returns how many it changed.
pub(crate) fn run(
    connection: &Connection,
    sql: &str,
    params: impl Params,
) -> Result<usize, StoreError> {
    let mut statement = connection.prepare_cached(sql).map_err(failed)?;
    statement.execute(params).map_err(failed)
}

/// Runs a statement whose count of changed rows doesn't matter.
pub(crate) fn exec(
    connection: &Connection,
    sql: &str,
    params: impl Params,
) -> Result<(), StoreError> {
    run(connection, sql, params).map(drop)
}

/// The two columns `sql` selects, row by row.
pub(crate) fn pairs<A: FromSql, B: FromSql>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
) -> Result<Vec<(A, B)>, StoreError> {
    rows(connection, sql, params, |row| {
        Ok((row.get(0)?, row.get(1)?))
    })
}

/// Runs a statement that changes one stored row, [`StoreError::Missing`] when it is gone (`what` names it).
pub(crate) fn change_one(
    connection: &Connection,
    sql: &str,
    params: impl Params,
    what: impl FnOnce() -> String,
) -> Result<(), StoreError> {
    match run(connection, sql, params)? {
        0 => Err(StoreError::Missing(what())),
        _ => Ok(()),
    }
}

/// The change history rows `sql` selects (detected_at, field, old_value, new_value), as stored.
pub(crate) fn dated_changes(
    connection: &Connection,
    sql: &str,
    owner: impl rusqlite::ToSql,
) -> Result<Vec<DatedChange>, StoreError> {
    rows(connection, sql, [owner], |row| {
        let at: Utc = row.get(0)?;
        Ok((
            at.0,
            FieldChange::new(
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ),
        ))
    })
}

/// One stored row's change history: `sql` inserts (owner, field, old, new, detected_at) into its change table.
pub(crate) struct History<'a> {
    pub sql: &'static str,
    pub owner: &'a dyn rusqlite::ToSql,
}

impl History<'_> {
    /// Adds `changes`, all detected at `now`.
    pub(crate) fn add(
        &self,
        connection: &Connection,
        changes: &[FieldChange],
        now: Timestamp,
    ) -> Result<(), StoreError> {
        for change in changes {
            let values =
                rusqlite::params![self.owner, change.field, change.old, change.new, Utc(now)];
            run(connection, self.sql, values)?;
        }
        Ok(())
    }
}
