/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:26:01.105488
+ Revised: 	2026/12/22 20:18:04.049721
*/

//! The schema's version and how a database is brought to it.
//!
//! A database is in one of these states when it opens:
//!
//! - **No tables** (a new file): every migration runs, the first one building the schema.
//! - **The Python app's, at one of the Alembic revisions taken over** ([`TAKEN_OVER_REVISIONS`]): its last
//!   revision's schema ([`HANDOVER_REVISION`]) is this app's first version, statement for statement (`schema.sql`).
//!   It is copied aside (`<file>.0x-backup`; a whole copy at the same revision that is there already is kept, any
//!   other is replaced), then in one transaction the tables and indexes the Python app's later revisions add are
//!   created (`revision_0014.sql`, `revision_0015.sql`: 0.17 and 0.18 update themselves straight to this app;
//!   0.14 to 0.18 leave revision 0013), `schema_version` records version 1 and `alembic_version` goes; the later
//!   migrations follow.
//! - **The Python app's at any other revision**: refused untouched; that Python app must be updated and opened
//!   once first (`startup.database_older`).
//! - **This app's** (`schema_version`): the migrations past its version run, or nothing does when there are none
//!   ("database schema up to date"). A version past the newest migration was written by a newer version of the
//!   app: refused untouched (`startup.database_newer`).
//! - **Tables, but neither version table**: not this app's database, refused untouched.
//!
//! Foreign keys are on for the app (every connection) and off while a migration runs: SQLite can only change a
//! table's columns by rebuilding it, which breaks references to it for the moment. [`in_migration`] turns them
//! off, then checks the references the migration left before committing: references it broke roll it all back;
//! ones broken before it (an older database's own) are logged and left alone, so they never stop the app from
//! starting.

mod backup;
mod checked;
mod handover;

use crate::errors::OpenError;
use handover::hand_over;
use rusqlite::{Connection, OptionalExtension};
use std::collections::BTreeSet;
use std::path::Path;

#[cfg(test)]
pub(crate) use backup::keep;
pub(crate) use checked::in_migration;
#[cfg(test)]
pub(crate) use handover::{LATER_REVISIONS, catch_up};

pub(super) const TARGET: &str = "bounty_board::database";

/// The last revision of the Python app's Alembic migrations: the schema this app takes over.
pub const HANDOVER_REVISION: &str = "0015";
/// The Alembic revisions of the Python app's databases this app takes over, oldest first: 0013, the one 0.14 to 0.18
/// leave (0.17 and 0.18 update themselves straight to this app), up to [`HANDOVER_REVISION`], the one 0.19 left.
pub const TAKEN_OVER_REVISIONS: [&str; 3] = ["0013", "0014", HANDOVER_REVISION];
/// The newest schema version this app knows (the last of its migrations).
pub const SCHEMA_VERSION: i64 = 1;

/// One step of the schema: what it runs, and the version it leaves.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Migration {
    pub version: i64,
    pub sql: &'static str,
}

/// The version table, made by the first migration and by the hand-over.
pub(super) const VERSION_TABLE: &str = include_str!("version_table.sql");

/// Every migration, oldest first. Version 1 is the Python app's last schema.
pub(crate) const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: concat!(
        include_str!("schema.sql"),
        "\n",
        include_str!("version_table.sql")
    ),
}];

/// What the file holds when it opens.
#[derive(Debug, PartialEq, Eq)]
enum Start {
    New,
    Version(i64),
    Alembic(BTreeSet<String>),
    Unrecognised,
}

/// Brings the database to the last of `migrations` (see the module's documentation); `path` is its file, for the
/// hand-over's backup.
pub(crate) fn migrate(
    connection: &mut Connection,
    path: &Path,
    migrations: &[Migration],
) -> Result<(), OpenError> {
    let latest = migrations.last().map_or(0, |m| m.version);
    match start(connection)? {
        Start::New => upgrade(connection, migrations, 0),
        Start::Version(version) if version > latest => {
            tracing::error!(target: TARGET, "database is newer than this app: schema version {version} unknown");
            Err(OpenError::TooNew { version })
        }
        Start::Version(version) => upgrade(connection, migrations, version),
        Start::Alembic(revisions) => {
            let Some(revision) = taken_over(&revisions) else {
                return Err(refuse_revisions(&revisions));
            };
            hand_over(connection, path, revision)?;
            upgrade(connection, migrations, 1)
        }
        Start::Unrecognised => {
            tracing::error!(target: TARGET, "the database file holds tables but no schema version");
            Err(OpenError::Unrecognised)
        }
    }
}

/// The revision of [`TAKEN_OVER_REVISIONS`] the Python app left the database at, when it left one only.
fn taken_over(revisions: &BTreeSet<String>) -> Option<&'static str> {
    let mut each = revisions.iter();
    match (each.next(), each.next()) {
        (Some(only), None) => TAKEN_OVER_REVISIONS
            .into_iter()
            .find(|known| *known == only.as_str()),
        _ => None,
    }
}

fn refuse_revisions(revisions: &BTreeSet<String>) -> OpenError {
    let revisions = if revisions.is_empty() {
        "none".to_owned()
    } else {
        revisions.iter().cloned().collect::<Vec<_>>().join(", ")
    };
    tracing::error!(
        target: TARGET,
        "the Python app left the database at Alembic revision(s) {revisions}, not {}: refused",
        TAKEN_OVER_REVISIONS.join(", ")
    );
    OpenError::PythonRevision { revisions }
}

/// The state the file is in.
fn start(connection: &Connection) -> rusqlite::Result<Start> {
    if has_table(connection, "schema_version")? {
        let version = connection
            .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
            .optional()?;
        return Ok(version.map_or(Start::Unrecognised, Start::Version));
    }
    if has_table(connection, "alembic_version")? {
        let mut statement = connection.prepare("SELECT version_num FROM alembic_version")?;
        let revisions = statement.query_map([], |row| row.get(0))?;
        return Ok(Start::Alembic(revisions.collect::<rusqlite::Result<_>>()?));
    }
    let sql = "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'";
    let tables = connection.query_row(sql, [], |row| row.get::<_, i64>(0));
    tables.map(|count| {
        if count == 0 {
            Start::New
        } else {
            Start::Unrecognised
        }
    })
}

fn has_table(connection: &Connection, name: &str) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |row| row.get(0),
    )
}

/// Runs the migrations past `current`, each in its own checked transaction.
fn upgrade(
    connection: &mut Connection,
    migrations: &[Migration],
    current: i64,
) -> Result<(), OpenError> {
    let pending: Vec<&Migration> = migrations.iter().filter(|m| m.version > current).collect();
    if pending.is_empty() {
        tracing::info!(target: TARGET, "database schema up to date");
        return Ok(());
    }
    for migration in pending {
        in_migration(connection, &|work| {
            work.execute_batch(&normalized(migration.sql))?;
            set_version(work, migration.version)
        })?;
    }
    tracing::info!(target: TARGET, "database schema upgraded");
    Ok(())
}

pub(super) fn set_version(work: &Connection, version: i64) -> rusqlite::Result<()> {
    let sql = "INSERT INTO schema_version (id, version) VALUES (1, ?1) \
         ON CONFLICT (id) DO UPDATE SET version = excluded.version";
    work.execute(sql, [version]).map(drop)
}

/// `sql` with Unix line ends, so the schema SQLite keeps is the Python app's whatever git checked out.
pub(super) fn normalized(sql: &str) -> String {
    sql.replace("\r\n", "\n")
}
