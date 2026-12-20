/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:01.311918
+ Revised: 	2026/12/20 02:48:22.174011
*/

//! Port: persistence, as repositories sharing one transaction.
//!
//! A use case begins a [`UnitOfWork`], uses the repositories it names through accessor traits (each repository
//! trait lives in the crate of its types: `EventStore` in events, `ProductStore` in products…), and commits it;
//! dropped without a commit, the work is rolled back. This crate keeps the transaction, the run log and the
//! counts every diagnostics report needs.
//!
//! ```ignore
//! fn check<F: UnitOfWorkFactory>(uow: &F) -> Result<(), StoreError>
//! where F::Work: Runs {
//!     let mut work = uow.begin()?;
//!     let run = work.runs().start(now)?;
//!     /* … */
//!     work.commit()
//! }
//! ```

use jiff::Timestamp;

/// A repository could not do what was asked; the detail is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The database refused or failed (locked, corrupt, full disk…).
    #[error("the database failed: {0}")]
    Failed(String),
    /// The stored row to change is gone (deleted meanwhile).
    #[error("not stored: {0}")]
    Missing(String),
}

/// A transaction over the repositories.
pub trait UnitOfWork {
    /// Makes every change of this work last; dropped without it, nothing does.
    fn commit(self) -> Result<(), StoreError>;
}

/// Begins transactions.
pub trait UnitOfWorkFactory: Send + Sync {
    type Work: UnitOfWork;

    fn begin(&self) -> Result<Self::Work, StoreError>;
}

/// How a check ended.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunOutcome {
    pub ok: bool,
    pub pages_found: i64,
    pub regionals_found: i64,
    pub alerts: i64,
    /// What went wrong, in words for the user; empty when nothing did.
    pub error: String,
    pub store_events_found: i64,
}

impl RunOutcome {
    /// A run that went well, with nothing counted yet.
    pub fn ok() -> Self {
        Self {
            ok: true,
            ..Self::default()
        }
    }

    /// A run that failed with `error`.
    pub fn failed(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: error.into(),
            ..Self::default()
        }
    }
}

/// One check as logged: started, maybe finished, with its outcome once it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRecord {
    pub id: i64,
    pub started_at: Timestamp,
    pub finished_at: Option<Timestamp>,
    pub outcome: Option<RunOutcome>,
}

/// The log of checks.
pub trait RunLog {
    /// Logs a check starting; returns its ID.
    fn start(&mut self, now: Timestamp) -> Result<i64, StoreError>;

    fn finish(
        &mut self,
        run_id: i64,
        outcome: &RunOutcome,
        now: Timestamp,
    ) -> Result<(), StoreError>;

    /// The latest check that finished; one still running (or cut off by the app closing) is not it. Its outcome is
    /// `None` when it was finished without a verdict.
    fn last(&mut self) -> Result<Option<RunRecord>, StoreError>;

    /// The latest check that went well.
    fn last_successful(&mut self) -> Result<Option<RunRecord>, StoreError>;
}

/// How much the app holds, for a diagnostics report: counts only, never rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DataCounts {
    pub tournaments: i64,
    pub store_events: i64,
    pub products: i64,
    pub players: i64,
    pub unread_alerts: i64,
}

/// The counts of what is stored.
pub trait StatsStore {
    fn counts(&mut self) -> Result<DataCounts, StoreError>;
}

/// A unit of work with the run log (Python's `uow.runs`).
pub trait Runs {
    fn runs(&mut self) -> &mut dyn RunLog;
}

/// A unit of work with the counts (Python's `uow.stats`).
pub trait Stats {
    fn stats(&mut self) -> &mut dyn StatsStore;
}
