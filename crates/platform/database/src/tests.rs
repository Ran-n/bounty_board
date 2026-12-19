/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:17.316957
+ Revised: 	2026/12/20 00:11:08.308093
*/

//! The database on real SQLite files in scratch folders: every repository (`tests/adapters/sqlite` of the Python
//! app), the migrations and the hand-over from the Python app's database.

mod auto_entries;
mod auto_entry_rules;
mod defects;
mod events;
mod handover;
mod migrations;
mod notifications;
mod players;
mod prizes_and_prices;
mod products;
mod runs_and_venues;
mod store_events;
mod time;
mod work;

use crate::{Database, Work};
use bounty_board_core::diff::{StoredPage, diff_pages, diff_regionals};
use bounty_board_core::events::Regional;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::testing::page;
use bounty_board_events::ports::Events;
use jiff::{SignedDuration, Timestamp};
use rusqlite::Connection;
use std::path::PathBuf;
use tempfile::TempDir;

/// A migrated database in a scratch folder, deleted with it.
pub(crate) struct Scratch {
    pub folder: TempDir,
    pub db: Database,
}

impl Scratch {
    /// A new database file, migrated.
    pub(crate) fn new() -> Self {
        let folder = scratch_folder();
        let db = Database::open(folder.path().join("test.db"))
            .unwrap_or_else(|error| panic!("a new database: {error}"));
        Self { folder, db }
    }

    /// A unit of work.
    pub(crate) fn work(&self) -> Work {
        self.db
            .begin()
            .unwrap_or_else(|error| panic!("a unit of work: {error}"))
    }

    /// A connection of its own, as the Python tests' `engine.begin()`: raw SQL, committed statement by statement.
    pub(crate) fn raw(&self) -> Connection {
        crate::database::connect(self.db.path()).unwrap_or_else(|error| panic!("{error}"))
    }

    /// `sql`'s one integer.
    pub(crate) fn count(&self, sql: &str) -> i64 {
        self.raw()
            .query_row(sql, [], |row| row.get(0))
            .unwrap_or_else(|error| panic!("{sql}: {error}"))
    }
}

/// A scratch folder (the system's temporary folder: never the app's data folder).
pub(crate) fn scratch_folder() -> TempDir {
    tempfile::Builder::new()
        .prefix("bounty-board-database-")
        .tempdir()
        .unwrap_or_else(|error| panic!("a scratch folder: {error}"))
}

/// A file in `folder`.
pub(crate) fn file_in(folder: &TempDir, name: &str) -> PathBuf {
    folder.path().join(name)
}

/// The one item of `items` (Python's `(item,) = items`).
pub(crate) fn only<T: std::fmt::Debug>(items: Vec<T>) -> T {
    let [item] = <[T; 1]>::try_from(items)
        .unwrap_or_else(|items| panic!("expected exactly one, got {items:#?}"));
    item
}

/// Runs `body` in a unit of work and commits it.
pub(crate) fn committed<T>(scratch: &Scratch, body: impl FnOnce(&mut Work) -> T) -> T {
    let mut work = scratch.work();
    let value = body(&mut work);
    work.commit()
        .unwrap_or_else(|error| panic!("commit: {error}"));
    value
}

/// The error `body` ends a unit of work with (it is rolled back).
pub(crate) fn failing<T: std::fmt::Debug>(
    scratch: &Scratch,
    body: impl FnOnce(&mut Work) -> Result<T, StoreError>,
) -> StoreError {
    let mut work = scratch.work();
    match body(&mut work) {
        Ok(value) => panic!("expected an error, got {value:?}"),
        Err(error) => error,
    }
}

/// A database refusal names SQLite's constraint (Python: an `IntegrityError`).
pub(crate) fn assert_integrity(error: &StoreError) {
    match error {
        StoreError::Failed(text) => assert!(text.contains("constraint failed"), "{text}"),
        other => panic!("expected a constraint failure, got {other:?}"),
    }
}

/// 2026-10-01 12:00 UTC.
pub(crate) fn t0() -> Timestamp {
    "2026-10-01T12:00:00Z"
        .parse()
        .unwrap_or_else(|error| panic!("{error}"))
}

/// A day after [`t0`].
pub(crate) fn t1() -> Timestamp {
    later(t0(), SignedDuration::from_hours(24))
}

pub(crate) fn later(moment: Timestamp, by: SignedDuration) -> Timestamp {
    moment
        .checked_add(by)
        .unwrap_or_else(|error| panic!("{error}"))
}

/// Stores the fake page and `regionals` on it at [`t0`]; returns their IDs.
pub(crate) fn seed(scratch: &Scratch, regionals: &[Regional]) -> Vec<i64> {
    let p = page(bounty_board_core::testing::REG_URL);
    committed(scratch, |work| {
        let events = work.events();
        events
            .apply_page_diff(&diff_pages(&[], &[p]), t0())
            .unwrap_or_else(|error| panic!("{error}"));
        events
            .apply_regional_diff(&diff_regionals(&[], regionals), t0())
            .unwrap_or_else(|error| panic!("{error}"))
    })
}

/// The stored pages, as `diff_pages` takes them.
pub(crate) fn stored_pages(work: &mut Work) -> Vec<StoredPage> {
    work.events()
        .stored_pages()
        .unwrap_or_else(|error| panic!("{error}"))
        .into_values()
        .collect()
}

/// `result`'s value, failing the test on an error.
pub(crate) fn ok<T>(result: Result<T, StoreError>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// Every SQL statement `run` sends on `work`'s connection, lower-cased (Python listened to SQLAlchemy's
/// `before_cursor_execute`).
pub(crate) fn statements(work: &mut Work, run: impl FnOnce(&mut Work)) -> Vec<String> {
    use std::sync::{Arc, Mutex, PoisonError};
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    let keep = move |sql: &str| {
        sink.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(sql.to_lowercase());
    };
    listening(work, keep, run);
    seen.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Runs `run`, calling `hear` with each SQL statement on `work`'s connection just before it starts.
pub(crate) fn listening<T>(
    work: &mut Work,
    hear: impl Fn(&str) + Send + 'static,
    run: impl FnOnce(&mut Work) -> T,
) -> T {
    use rusqlite::trace::{TraceEvent, TraceEventCodes};
    let listen = move |event: TraceEvent<'_>| {
        if let TraceEvent::Stmt(_, sql) = event {
            hear(sql);
        }
    };
    let connection = work.connection_mut();
    ok(connection
        .trace_v2(TraceEventCodes::SQLITE_TRACE_STMT, Some(listen))
        .map_err(crate::errors::failed));
    let value = run(work);
    ok(work
        .connection_mut()
        .trace_v2(TraceEventCodes::empty(), None::<fn(TraceEvent<'_>)>)
        .map_err(crate::errors::failed));
    value
}
