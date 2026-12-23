/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:06.680836
+ Revised: 	2026/12/15 16:23:24.141972
*/

//! In-memory fakes of this crate's ports (`tests/fakes.py`'s part for the events), for the tests of this crate
//! and the crates above it (feature `test-support`): the site, the event and prize stores, and a transaction over
//! any state built from them.

mod event_store;
mod prize_store;
mod site_check;
mod source;

pub use event_store::MemoryEventStore;
pub use prize_store::MemoryPrizeStore;
pub use site_check::store_site;
pub use source::{FakeEventSource, PICTURES, PRIZES, SiteAnswers, prize_pictures, prizes};

use crate::ports::{EventStore, Events, PrizeStore, Prizes};
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Transactions over a state held in memory: each work starts from a copy and writes it back on commit, so a
/// work dropped without a commit changes nothing. Clones share the state.
#[derive(Debug, Default)]
pub struct MemoryUow<S> {
    shared: Arc<Mutex<S>>,
    failing: Arc<Mutex<Option<StoreError>>>,
}

impl<S> Clone for MemoryUow<S> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            failing: Arc::clone(&self.failing),
        }
    }
}

impl<S: Clone> MemoryUow<S> {
    pub fn new(state: S) -> Self {
        Self {
            shared: Arc::new(Mutex::new(state)),
            failing: Arc::default(),
        }
    }

    /// What is committed now.
    pub fn state(&self) -> S {
        locked(&self.shared).clone()
    }

    /// Changes the committed state directly (seeding a test).
    pub fn update<R>(&self, change: impl FnOnce(&mut S) -> R) -> R {
        change(&mut locked(&self.shared))
    }

    /// Every transaction begun from now on fails with `error` (`None`: they work again).
    pub fn fail_with(&self, error: Option<StoreError>) {
        *locked(&self.failing) = error;
    }
}

impl<S: Clone + Send> UnitOfWorkFactory for MemoryUow<S> {
    type Work = MemoryWork<S>;

    fn begin(&self) -> Result<MemoryWork<S>, StoreError> {
        if let Some(error) = locked(&self.failing).clone() {
            return Err(error);
        }
        Ok(MemoryWork {
            state: self.state(),
            shared: Arc::clone(&self.shared),
        })
    }
}

/// One transaction of a [`MemoryUow`].
#[derive(Debug)]
pub struct MemoryWork<S> {
    pub state: S,
    shared: Arc<Mutex<S>>,
}

impl<S> UnitOfWork for MemoryWork<S> {
    fn commit(self) -> Result<(), StoreError> {
        *locked(&self.shared) = self.state;
        Ok(())
    }
}

/// A state that holds the events.
pub trait HasEvents {
    fn event_store(&mut self) -> &mut MemoryEventStore;
}

/// A state that holds the prizes.
pub trait HasPrizes {
    fn prize_store(&mut self) -> &mut MemoryPrizeStore;
}

impl<S: HasEvents> Events for MemoryWork<S> {
    fn events(&mut self) -> &mut dyn EventStore {
        self.state.event_store()
    }
}

impl<S: HasPrizes> Prizes for MemoryWork<S> {
    fn prizes(&mut self) -> &mut dyn PrizeStore {
        self.state.prize_store()
    }
}

/// The events and the prizes, what this crate's use cases need.
#[derive(Debug, Clone, Default)]
pub struct EventsState {
    pub events: MemoryEventStore,
    pub prizes: MemoryPrizeStore,
}

impl HasEvents for EventsState {
    fn event_store(&mut self) -> &mut MemoryEventStore {
        &mut self.events
    }
}

impl HasPrizes for EventsState {
    fn prize_store(&mut self) -> &mut MemoryPrizeStore {
        &mut self.prizes
    }
}
