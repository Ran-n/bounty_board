/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.491940
+ Revised: 	2026/12/20 17:14:08.014379
*/

//! A refusal because of another entry within two hours (`TimeClash`), named after that entry when it is among the
//! store events the app has.

use super::StoreEntries;
use crate::TARGET;
use crate::conditions::CLASH_WINDOW;
use crate::entry_text::when_text;
use crate::errors::EntryError;
use crate::outcome::{EntryOutcome, EntryResult};
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_players::Players;
use bounty_board_stores::{StoreEvent, StoreEvents};
use std::collections::{BTreeMap, BTreeSet};

impl<F> StoreEntries<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents,
{
    /// `TimeClash`, naming the player's entry it clashes with: read from TCG+ again, then the one starting within
    /// [`CLASH_WINDOW`] of the event among the store events the app has. Unnamed when it has none.
    pub(crate) fn clash(&self, player_id: i64, event_id: i64) -> Result<EntryResult, EntryError> {
        let entered = self.entries_for_clash(player_id)?;
        let events: BTreeMap<i64, StoreEvent> = {
            let mut work = self.uow.begin()?;
            work.store_events()
                .tracked()?
                .into_iter()
                .map(|t| (t.event.id, t.event))
                .collect()
        };
        let Some(target) = events.get(&event_id) else {
            tracing::info!(target: TARGET, "TCG+ event {event_id} is not among the store events; its clash is left unnamed");
            return Ok(EntryResult::new(EntryOutcome::TimeClash));
        };
        let start = target.starts_at.timestamp();
        let gap = |other: &StoreEvent| other.starts_at.timestamp().duration_since(start).abs();
        let closest = entered
            .iter()
            .filter(|id| **id != event_id)
            .filter_map(|id| events.get(id))
            .filter(|other| gap(other) <= CLASH_WINDOW)
            .min_by_key(|other| gap(other));
        let Some(other) = closest else {
            tracing::info!(target: TARGET, "player {player_id}'s entry clashing with TCG+ event {event_id} is not among the store events");
            return Ok(EntryResult::new(EntryOutcome::TimeClash));
        };
        tracing::info!(target: TARGET, "player {player_id}, TCG+ event {event_id} clashes with their entry in event {}", other.id);
        let tr = bounty_board_i18n::shared();
        let when = when_text(tr, other);
        let named = tr.t(
            "entry.clash_with",
            &[("store", &other.store_name), ("when", &when)],
        );
        Ok(EntryResult::with_detail(EntryOutcome::TimeClash, named))
    }

    /// The player's entries, read from TCG+ again; the ones known when TCG+ can't be read.
    fn entries_for_clash(&self, player_id: i64) -> Result<BTreeSet<i64>, EntryError> {
        let session = self.session(player_id);
        match self.call(player_id, |token| self.ports.api.entered(token)) {
            Ok(entered) => {
                self.learn(session, entered.clone());
                Ok(entered)
            }
            Err(EntryError::Source(error)) => {
                tracing::warn!(target: TARGET, "player {player_id}'s TCG+ entries unreadable to name the clash: {error}");
                Ok(self
                    .known_entries()
                    .get(&player_id)
                    .cloned()
                    .unwrap_or_default())
            }
            Err(error) => Err(error),
        }
    }
}
