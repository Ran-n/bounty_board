/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:26:01.156554
+ Revised: 	2026/12/19 23:00:06.992658
*/

//! Taking over the Python app's database at its last Alembic revision.

use super::backup::back_up;
use super::{HANDOVER_REVISION, TARGET, VERSION_TABLE, in_migration, normalized, set_version};
use crate::errors::OpenError;
use rusqlite::Connection;
use std::path::Path;

/// Takes over the Python app's database at [`HANDOVER_REVISION`] as schema version 1.
pub(super) fn hand_over(connection: &mut Connection, path: &Path) -> Result<(), OpenError> {
    back_up(connection, path)?;
    in_migration(connection, &|work| {
        work.execute_batch(&normalized(VERSION_TABLE))?;
        set_version(work, 1)?;
        work.execute_batch("DROP TABLE alembic_version")
    })?;
    tracing::info!(
        target: TARGET,
        "database taken over from the Python app at Alembic revision {HANDOVER_REVISION} as schema version 1"
    );
    Ok(())
}
