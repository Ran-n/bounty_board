/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:26:01.156554
+ Revised: 	2026/12/22 18:28:16.141698
*/

//! Taking over the Python app's database at one of the Alembic revisions taken over, as its last revision.

use super::backup::back_up;
use super::{HANDOVER_REVISION, TARGET, VERSION_TABLE, in_migration, normalized, set_version};
use crate::errors::OpenError;
use rusqlite::Connection;
use std::path::Path;

/// The Python app's revisions after the oldest one taken over, oldest first, each with what its Alembic migration
/// creates (only tables and indexes), statement for statement as `schema.sql` holds them.
pub(crate) const LATER_REVISIONS: [(&str, &str); 2] = [
    ("0014", include_str!("../revision_0014.sql")),
    ("0015", include_str!("../revision_0015.sql")),
];

/// What brings a database at Alembic revision `from` to [`HANDOVER_REVISION`]: the later revisions' SQL, in order.
pub(crate) fn catch_up(from: &str) -> impl Iterator<Item = &'static str> {
    LATER_REVISIONS
        .into_iter()
        .filter(move |(revision, _)| *revision > from)
        .map(|(_, sql)| sql)
}

/// Takes over the Python app's database at Alembic revision `from` as schema version 1, the revisions after it
/// first created as the Python app's migrations create them.
pub(super) fn hand_over(
    connection: &mut Connection,
    path: &Path,
    from: &str,
) -> Result<(), OpenError> {
    back_up(connection, path, from)?;
    in_migration(connection, &|work| {
        for sql in catch_up(from) {
            work.execute_batch(&normalized(sql))?;
        }
        work.execute_batch(&normalized(VERSION_TABLE))?;
        set_version(work, 1)?;
        work.execute_batch("DROP TABLE alembic_version")
    })?;
    if from != HANDOVER_REVISION {
        tracing::info!(
            target: TARGET,
            "database at Alembic revision {from} brought to {HANDOVER_REVISION} as the Python app's migrations bring it"
        );
    }
    tracing::info!(
        target: TARGET,
        "database taken over from the Python app at Alembic revision {HANDOVER_REVISION} as schema version 1"
    );
    Ok(())
}
