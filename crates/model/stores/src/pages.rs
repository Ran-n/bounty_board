/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:04.884937
+ Revised: 	2026/12/20 16:32:05.766589
*/

//! Use case: the full TCG+ page of a store event, read when the user opens it.
//!
//! What was read is kept for [`FRESH_FOR`], so closing and reopening an event, or seeing it on both the Stores and
//! the Map tab, costs no new request, while the number of players entered stays close to what TCG+ shows. Kept in
//! memory only: nothing here is tracked or alerted on. One read of an event's page runs at a time: whoever asks
//! for it meanwhile gets that read's answer, a failure included.

use crate::TARGET;
use crate::details::StoreEventDetails;
use crate::ports::StoreEventDetailSource;
use bounty_board_core::clock::Clock;
use bounty_board_core::failures::SourceError;
use jiff::SignedDuration;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// How long a page read stays good enough to show again without asking TCG+.
pub const FRESH_FOR: SignedDuration = SignedDuration::from_mins(5);

type Outcome = Result<StoreEventDetails, SourceError>;

/// The store event pages read, and the reads under way.
pub struct StoreEventPages {
    source: Arc<dyn StoreEventDetailSource>,
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    read: HashMap<i64, StoreEventDetails>,
    /// Per event, the read under way (at most one at a time per event).
    in_flight: HashMap<i64, Arc<Flight>>,
}

impl StoreEventPages {
    pub fn new(source: Arc<dyn StoreEventDetailSource>, clock: Arc<dyn Clock>) -> Self {
        Self {
            source,
            clock,
            state: Mutex::default(),
        }
    }

    /// The event's page: the one read in the last [`FRESH_FOR`], else TCG+'s now. `Err` when TCG+ can't be read;
    /// what was read before is kept.
    pub fn read(&self, event_id: i64) -> Outcome {
        if let Some(known) = self.last_read(event_id) {
            let fresh = known
                .read_at
                .is_some_and(|at| self.clock.now().duration_since(at) < FRESH_FOR);
            if fresh {
                return Ok(known);
            }
        }
        self.read_fresh(event_id)
    }

    /// The event's page as TCG+ shows it now, whatever was read before.
    pub fn read_fresh(&self, event_id: i64) -> Outcome {
        let (flight, leader) = {
            let mut state = self.lock();
            match state.in_flight.get(&event_id) {
                Some(flight) => (Arc::clone(flight), false),
                None => {
                    let flight = Arc::new(Flight::default());
                    state.in_flight.insert(event_id, Arc::clone(&flight));
                    (flight, true)
                }
            }
        };
        if !leader {
            tracing::debug!(target: TARGET, "TCG+ event {event_id} is being read already; waiting for it");
            return flight.wait();
        }
        let mut lead = Lead {
            pages: self,
            event_id,
            flight: &flight,
            landed: false,
        };
        let outcome = self
            .source
            .details(event_id)
            .map(|details| StoreEventDetails {
                read_at: Some(self.clock.now()),
                ..details
            });
        lead.land(&outcome);
        if let Ok(details) = &outcome {
            tracing::info!(target: TARGET, "read TCG+ event {event_id}: {} entered", details.applicants);
        }
        outcome
    }

    /// What was last read for the event, however old; `None` when it never was.
    pub fn last_read(&self, event_id: i64) -> Option<StoreEventDetails> {
        self.lock().read.get(&event_id).cloned()
    }

    /// How many reads are under way.
    pub fn reads_under_way(&self) -> usize {
        self.lock().in_flight.len()
    }

    /// How many callers are in the read of the event under way, the one leading it included.
    #[cfg(test)]
    pub(crate) fn callers_of(&self, event_id: i64) -> usize {
        let state = self.lock();
        let flight = state.in_flight.get(&event_id);
        flight.map_or(0, |flight| Arc::strong_count(flight) - 1)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The read a caller leads: its outcome is kept (when it is a page) and no longer under way in one step, so
/// nobody arriving in between reads it a second time. Dropped without landing (the source panicked), the
/// read ends for the others with an error instead of leaving them waiting for ever.
struct Lead<'a> {
    pages: &'a StoreEventPages,
    event_id: i64,
    flight: &'a Flight,
    landed: bool,
}

impl Lead<'_> {
    fn land(&mut self, outcome: &Outcome) {
        {
            let mut state = self.pages.lock();
            if let Ok(details) = outcome {
                state.read.insert(self.event_id, details.clone());
            }
            state.in_flight.remove(&self.event_id);
        }
        self.flight.finish(outcome.clone());
        self.landed = true;
    }
}

impl Drop for Lead<'_> {
    fn drop(&mut self) {
        if !self.landed {
            let broken = SourceError::Unreachable(format!(
                "TCG+ event {}: the read broke off",
                self.event_id
            ));
            tracing::error!(target: TARGET, "{broken}");
            self.pages.lock().in_flight.remove(&self.event_id);
            self.flight.finish(Err(broken));
        }
    }
}

/// One read of an event's page under way, and what the callers that arrive meanwhile wait for.
#[derive(Default)]
struct Flight {
    outcome: Mutex<Option<Outcome>>,
    finished: Condvar,
}

impl Flight {
    fn finish(&self, outcome: Outcome) {
        *self.outcome.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome);
        self.finished.notify_all();
    }

    fn wait(&self) -> Outcome {
        let outcome = self.outcome.lock().unwrap_or_else(PoisonError::into_inner);
        let outcome = self
            .finished
            .wait_while(outcome, |outcome| outcome.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        outcome
            .clone()
            .unwrap_or_else(|| unreachable!("waited for it"))
    }
}
