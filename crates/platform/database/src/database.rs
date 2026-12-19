/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:26:01.079090
+ Revised: 	2026/12/16 04:46:17.612802
*/

//! The database file: its connections, and the units of work begun on them.
//!
//! Every connection has foreign keys on, the write-ahead log, and waits up to 30 seconds for another writer, as
//! the Python app's (`make_engine`). A few stay open between units of work, as SQLAlchemy's pool kept them: the
//! last connection to close would checkpoint and delete the write-ahead log each time.

use crate::errors::{OpenError, failed};
use crate::migrate::{MIGRATIONS, migrate};
use crate::work::Work;
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long a connection waits for another writer before it fails (Python's `timeout`).
const BUSY_TIMEOUT: Duration = Duration::from_secs(30);
/// Connections kept open between units of work (SQLAlchemy's pool size).
const IDLE_CONNECTIONS: usize = 5;

/// The app's database: opened and brought up to date by [`Database::open`], then the factory of every unit of
/// work. Clones share the file and its connections.
#[derive(Debug, Clone)]
pub struct Database {
    shared: Arc<Shared>,
}

/// The file and its idle connections.
#[derive(Debug)]
pub(crate) struct Shared {
    path: PathBuf,
    idle: Mutex<Vec<Connection>>,
}

impl Database {
    /// Opens the database at `path`, creating it when there is none, and brings its schema up to date: a database
    /// the Python app left at its last revision is taken over, one it left at another is refused, and so is one a
    /// newer version of this app upgraded ([`OpenError`]).
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, OpenError> {
        let path = path.into();
        let mut connection = connect(&path)?;
        migrate(&mut connection, &path, MIGRATIONS)?;
        Ok(Self::with_connection(path, connection))
    }

    pub(crate) fn with_connection(path: PathBuf, connection: Connection) -> Self {
        Self {
            shared: Arc::new(Shared {
                path,
                idle: Mutex::new(vec![connection]),
            }),
        }
    }

    /// The file, as given.
    pub fn path(&self) -> &Path {
        &self.shared.path
    }
}

impl UnitOfWorkFactory for Database {
    type Work = Work;

    fn begin(&self) -> Result<Work, StoreError> {
        let connection = self.shared.take()?;
        Ok(Work::new(connection, Arc::clone(&self.shared)))
    }
}

impl Shared {
    /// An idle connection, or a new one.
    fn take(&self) -> Result<Connection, StoreError> {
        match self.idle().pop() {
            Some(connection) => Ok(connection),
            None => connect(&self.path).map_err(failed),
        }
    }

    /// Keeps `connection` for the next unit of work, unless enough are kept already.
    pub(crate) fn give_back(&self, connection: Connection) {
        let mut idle = self.idle();
        if idle.len() < IDLE_CONNECTIONS {
            idle.push(connection);
        }
    }

    fn idle(&self) -> MutexGuard<'_, Vec<Connection>> {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A connection to the file at `path` as the app uses one. The name is a plain path, never read as a `file:` URI.
pub(crate) fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.query_row("PRAGMA journal_mode=WAL", [], |row| row.get::<_, String>(0))?;
    Ok(connection)
}
