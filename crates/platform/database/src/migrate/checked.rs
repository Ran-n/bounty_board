/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:26:01.131165
+ Revised: 	2026/12/19 23:14:36.915382
*/

//! A migration's transaction: foreign keys off while it runs, the references it leaves checked before it commits
//! (see the parent module's documentation).

use super::TARGET;
use crate::errors::OpenError;
use rusqlite::{Connection, Transaction};
use std::collections::BTreeSet;

/// A row of `PRAGMA foreign_key_check`: table, row ID, referred table, foreign key index.
type BrokenReference = (String, Option<i64>, String, i64);

/// Runs `step` in one transaction with foreign keys off (see the module's documentation), checked before
/// committing; foreign keys are turned back on afterwards whatever happened, and a failure to do so is returned, or
/// logged when the migration failed too.
pub(crate) fn in_migration(
    connection: &mut Connection,
    step: &dyn Fn(&Connection) -> rusqlite::Result<()>,
) -> Result<(), OpenError> {
    connection.pragma_update(None, "foreign_keys", "OFF")?;
    let outcome = checked(connection.transaction(), step);
    let back_on = connection.pragma_update(None, "foreign_keys", "ON");
    if outcome.is_err()
        && let Err(error) = &back_on
    {
        // only one error can be returned, and the migration's says what went wrong first
        tracing::error!(target: TARGET, "foreign keys could not be turned back on after a failed migration: {error}");
    }
    outcome?;
    back_on.map_err(OpenError::from)
}

fn checked(
    work: rusqlite::Result<Transaction<'_>>,
    step: &dyn Fn(&Connection) -> rusqlite::Result<()>,
) -> Result<(), OpenError> {
    let work = work?;
    let before = broken_references(&work)?;
    if !before.is_empty() {
        tracing::warn!(
            target: TARGET,
            "database already had {} broken reference(s) in {}",
            before.len(),
            listed(&before)
        );
    }
    step(&work)?;
    let broken: BTreeSet<BrokenReference> = broken_references(&work)?
        .difference(&before)
        .cloned()
        .collect();
    if !broken.is_empty() {
        tracing::error!(
            target: TARGET,
            "migration left {} broken reference(s) in {}; rolled back",
            broken.len(),
            listed(&broken)
        );
        return Err(OpenError::BrokenReferences {
            tables: tables(&broken),
        });
    }
    work.commit().map_err(OpenError::from)
}

fn broken_references(connection: &Connection) -> rusqlite::Result<BTreeSet<BrokenReference>> {
    let mut statement = connection.prepare("PRAGMA foreign_key_check")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })?;
    rows.collect()
}

fn tables(rows: &BTreeSet<BrokenReference>) -> Vec<String> {
    let names: BTreeSet<&String> = rows.iter().map(|row| &row.0).collect();
    names.into_iter().cloned().collect()
}

/// The tables as Python wrote the list (`['delivery', 'notification']`).
fn listed(rows: &BTreeSet<BrokenReference>) -> String {
    let quoted: Vec<String> = tables(rows)
        .iter()
        .map(|name| format!("'{name}'"))
        .collect();
    format!("[{}]", quoted.join(", "))
}
