/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:17.436468
+ Revised: 	2026/12/16 04:46:17.538426
*/

//! One unit of work: a transaction over every repository.
//!
//! Like the Python app's session on `sqlite3`, a unit of work reads without a transaction until its first write,
//! which begins one (`BEGIN IMMEDIATE`: it waits up to the busy timeout for another writer, never fails half-way
//! because one wrote meanwhile). So a long check never makes the window's reads wait, and the reads after a write
//! see it. [`UnitOfWork::commit`] keeps the writes; dropped without it, they are rolled back.

use crate::database::Shared;
use crate::errors::failed;
use bounty_board_alerts::log::{NotificationLog, Notifications};
use bounty_board_core::store::{RunLog, Runs, Stats, StatsStore, StoreError, UnitOfWork};
use bounty_board_entries::ports::{Arming, AutoEntryRuleStore, AutoEntryStore, EntryRules};
use bounty_board_events::ports::{EventStore, Events, PrizeStore, Prizes};
use bounty_board_players::ports::{Attendance, AttendanceStore, PlayerStore, Players};
use bounty_board_products::ports::{Prices, ProductStore, Products, TicketPriceStore};
use bounty_board_stores::ports::{StoreEventStore, StoreEvents, VenueCache, Venues};
use rusqlite::Connection;
use std::sync::Arc;

const TARGET: &str = "bounty_board::database";

/// A transaction over every repository (Python's `SqlUnitOfWork`). Each accessor hands back the work itself.
#[derive(Debug)]
pub struct Work {
    connection: Option<Connection>,
    shared: Arc<Shared>,
    writing: Writing,
}

/// Whether the work has begun its transaction (with its first write).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Writing {
    Not,
    Begun,
}

impl Work {
    pub(crate) fn new(connection: Connection, shared: Arc<Shared>) -> Self {
        Self {
            connection: Some(connection),
            shared,
            writing: Writing::Not,
        }
    }

    /// The connection, to read.
    pub(crate) fn reading(&self) -> &Connection {
        self.connection
            .as_ref()
            .unwrap_or_else(|| unreachable!("a unit of work keeps its connection until it ends"))
    }

    /// The connection itself, for the tests that listen to the statements it runs.
    #[cfg(test)]
    pub(crate) fn connection_mut(&mut self) -> &mut Connection {
        self.connection
            .as_mut()
            .unwrap_or_else(|| unreachable!("a unit of work keeps its connection until it ends"))
    }

    /// The connection, in the transaction (begun now when this is the first write).
    pub(crate) fn writing(&mut self) -> Result<&Connection, StoreError> {
        if self.writing == Writing::Not {
            self.reading()
                .execute_batch("BEGIN IMMEDIATE")
                .map_err(failed)?;
            self.writing = Writing::Begun;
        }
        Ok(self.reading())
    }
}

impl UnitOfWork for Work {
    fn commit(mut self) -> Result<(), StoreError> {
        if self.writing == Writing::Begun {
            self.reading().execute_batch("COMMIT").map_err(failed)?;
            self.writing = Writing::Not;
        }
        Ok(())
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let Some(connection) = self.connection.take() else {
            unreachable!("a unit of work is dropped once")
        };
        if self.writing == Writing::Begun
            && let Err(error) = connection.execute_batch("ROLLBACK")
        {
            tracing::warn!(target: TARGET, "a unit of work could not roll back: {error}; its connection is closed");
            return;
        }
        self.shared.give_back(connection);
    }
}

impl Events for Work {
    fn events(&mut self) -> &mut dyn EventStore {
        self
    }
}

impl Prizes for Work {
    fn prizes(&mut self) -> &mut dyn PrizeStore {
        self
    }
}

impl Notifications for Work {
    fn notifications(&mut self) -> &mut dyn NotificationLog {
        self
    }
}

impl Runs for Work {
    fn runs(&mut self) -> &mut dyn RunLog {
        self
    }
}

impl Stats for Work {
    fn stats(&mut self) -> &mut dyn StatsStore {
        self
    }
}

impl Venues for Work {
    fn venues(&mut self) -> &mut dyn VenueCache {
        self
    }
}

impl StoreEvents for Work {
    fn store_events(&mut self) -> &mut dyn StoreEventStore {
        self
    }
}

impl Prices for Work {
    fn prices(&mut self) -> &mut dyn TicketPriceStore {
        self
    }
}

impl Products for Work {
    fn products(&mut self) -> &mut dyn ProductStore {
        self
    }
}

impl Players for Work {
    fn players(&mut self) -> &mut dyn PlayerStore {
        self
    }
}

impl Attendance for Work {
    fn attendance(&mut self) -> &mut dyn AttendanceStore {
        self
    }
}

impl Arming for Work {
    fn auto_entries(&mut self) -> &mut dyn AutoEntryStore {
        self
    }
}

impl EntryRules for Work {
    fn auto_entry_rules(&mut self) -> &mut dyn AutoEntryRuleStore {
        self
    }
}
