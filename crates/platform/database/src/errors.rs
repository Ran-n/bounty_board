/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:26:01.001997
+ Revised: 	2026/12/22 18:28:16.256403
*/

//! What can keep the database from opening, and the one repository error every SQLite failure becomes.

use bounty_board_core::store::StoreError;

/// The database could not be opened or brought up to date. Nothing was changed when it says so, except for
/// [`OpenError::Sqlite`], which can come from a step half-way (each step is one transaction, rolled back whole).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum OpenError {
    /// SQLite refused or failed (no access, a locked or corrupt file, a full disk…).
    #[error("the database failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The Python app last left the database at an Alembic revision other than the ones this app takes over from
    /// ([`crate::TAKEN_OVER_REVISIONS`]): that Python app must be updated and opened once first.
    #[error(
        "the database is at Alembic revision(s) {revisions}; only revisions {} are taken over from the Python app",
        crate::TAKEN_OVER_REVISIONS.join(", ")
    )]
    PythonRevision { revisions: String },
    /// A newer version of this app upgraded the database past what this one knows.
    #[error("the database is at schema version {version}, newer than this app knows")]
    TooNew { version: i64 },
    /// The file holds tables but no schema version of this app's or of the Python app's.
    #[error("the file holds tables but no schema version: not a Bounty Board database")]
    Unrecognised,
    /// The copy of the Python app's database could not be put beside it (a file in use, no access…).
    #[error("the database backup failed: {0}")]
    Backup(#[from] std::io::Error),
    /// The copy of the Python app's database is not whole, or not at the revision it is taken over from.
    #[error("the database backup is unusable: {reason}")]
    UnusableBackup { reason: String },
    /// A migration left rows pointing at rows that don't exist; it was rolled back.
    #[error("broken references in {}", tables.join(", "))]
    BrokenReferences { tables: Vec<String> },
}

impl OpenError {
    /// What to tell the user, translated, when the refusal is theirs to fix; `None` when the log says why (the
    /// start-up failure message points there).
    pub fn user_message(&self) -> Option<String> {
        match self {
            Self::TooNew { .. } => Some(bounty_board_i18n::t("startup.database_newer")),
            Self::PythonRevision { .. } => Some(bounty_board_i18n::t("startup.database_older")),
            _ => None,
        }
    }
}

/// A SQLite failure as the repositories report it.
pub(crate) fn failed(error: rusqlite::Error) -> StoreError {
    StoreError::Failed(error.to_string())
}
