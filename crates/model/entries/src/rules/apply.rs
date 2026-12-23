/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.442675
+ Revised: 	2026/12/23 15:00:17.472843
*/

//! Arming what the rules match.

use super::{AutoEntryRules, RETRY_AFTER};
use crate::TARGET;
use crate::auto_entry_rules::{AutoEntryRule, Match, pick, rule_matches, specificity};
use crate::errors::EntryError;
use crate::ports::{Arming, EntryRules};
use crate::store_entries::{Entering, locked};
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_players::Players;
use bounty_board_settings::{StoreEventSettings, home_of};
use bounty_board_stores::{StoreEvent, StoreEvents, distance_from};
use jiff::Timestamp;
use std::collections::{BTreeMap, BTreeSet};

/// What one [`AutoEntryRules::apply`] reads once for every player.
struct World {
    now: Timestamp,
    stores: StoreEventSettings,
    events: Vec<StoreEvent>,
    distances: BTreeMap<i64, Option<f64>>,
    rules: Vec<AutoEntryRule>,
    /// (player, event) armed already.
    armed: BTreeSet<(i64, i64)>,
    /// (player, event) already armed, or disarmed by hand.
    left_alone: BTreeSet<(i64, i64)>,
}

/// One player's ready rules and the events they are armed for or entered in already.
struct Own<'a> {
    player_id: i64,
    rules: Vec<&'a AutoEntryRule>,
    taken: Vec<StoreEvent>,
}

impl<F> AutoEntryRules<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents + Arming + EntryRules,
{
    /// Arms every event a signed-in player's rules match (see the module's notes); how many were armed.
    pub fn apply(&self) -> Result<usize, EntryError> {
        let Some(world) = self.world()? else {
            return Ok(0);
        };
        let signed_in: BTreeSet<i64> = match self.parts.entries.accounts() {
            Ok(accounts) => accounts.into_keys().collect(),
            Err(error) => {
                tracing::error!(target: TARGET, "automatic entry rules not applied: the TCG+ sessions are unreadable ({error})");
                return Ok(0);
            }
        };
        let players: BTreeSet<i64> = world.rules.iter().map(|r| r.player_id).collect();
        let mut done = 0;
        for player_id in players.intersection(&signed_in) {
            done += self.apply_player(*player_id, &world)?;
        }
        Ok(done)
    }

    /// Everything `apply` reads once; `None` when there is no rule.
    fn world(&self) -> Result<Option<World>, EntryError> {
        let now = self.parts.clock.now();
        let settings = self.parts.settings.current();
        let mut work = self.uow.begin()?;
        let rules = work.auto_entry_rules().all()?;
        if rules.is_empty() {
            return Ok(None);
        }
        let events: Vec<StoreEvent> = work
            .store_events()
            .tracked()?
            .into_iter()
            .filter(|t| t.removed_at.is_none() && !t.event.cancelled)
            .map(|t| t.event)
            .collect();
        let armed: BTreeSet<(i64, i64)> = work
            .auto_entries()
            .armed()?
            .iter()
            .map(|a| (a.player_id, a.event_id))
            .collect();
        // After the armed ones: an alarm turned off between both reads is then among the skipped, not armed again.
        let skipped = work.auto_entry_rules().skipped()?;
        let origin = home_of(&settings);
        Ok(Some(World {
            now,
            stores: settings.stores.clone(),
            distances: events
                .iter()
                .map(|e| (e.id, distance_from(origin, e)))
                .collect(),
            events,
            rules,
            left_alone: armed.union(&skipped).copied().collect(),
            armed,
        }))
    }

    fn apply_player(&self, player_id: i64, world: &World) -> Result<usize, EntryError> {
        let own = Own {
            player_id,
            rules: world
                .rules
                .iter()
                .filter(|r| r.player_id == player_id && r.ready())
                .collect(),
            taken: world
                .events
                .iter()
                .filter(|e| {
                    world.armed.contains(&(player_id, e.id))
                        || self.parts.entries.entered(player_id, e.id) == Some(true)
                })
                .cloned()
                .collect(),
        };
        let matches = self.matches(&own, world);
        let candidates: Vec<i64> = matches.iter().map(|m| m.event.id).collect();
        let chosen = pick(matches, &own.taken);
        for event_id in candidates {
            if !chosen.iter().any(|e| e.id == event_id) {
                tracing::info!(target: TARGET, "player {player_id}: TCG+ event {event_id} not armed, it clashes with another");
            }
        }
        let mut done = 0;
        for event in &chosen {
            done += usize::from(self.try_arm(player_id, event, world.now)?);
        }
        Ok(done)
    }

    /// The events the player's rules match that are still to arm, each with its most specific rule's rank.
    fn matches(&self, own: &Own<'_>, w: &World) -> Vec<Match> {
        let mut found = Vec::new();
        for event in &w.events {
            let key = (own.player_id, event.id);
            let opens_later = event
                .registration_opens_at
                .is_some_and(|opens| opens > w.now);
            if w.left_alone.contains(&key)
                || own.taken.iter().any(|t| t == event)
                || !opens_later
                || !self.askable(key, w.now)
            {
                continue;
            }
            let distance = w.distances.get(&event.id).copied().flatten();
            let rank = own
                .rules
                .iter()
                .filter(|r| rule_matches(r, event, &w.stores, distance))
                .map(|r| specificity(r))
                .min();
            if let Some(rank) = rank {
                found.push(Match {
                    event: event.clone(),
                    rank,
                });
            }
        }
        found
    }

    fn askable(&self, key: (i64, i64), now: Timestamp) -> bool {
        let asked = locked(&self.asked);
        let failed = asked.failed.get(&key);
        !asked.refused.contains(&key)
            // Also when it failed in the future: the PC's clock was put back since.
            && failed.is_none_or(|at| now < *at || now.duration_since(*at) >= RETRY_AFTER)
    }

    /// Arms the player for the event; whether it worked.
    fn try_arm(
        &self,
        player_id: i64,
        event: &StoreEvent,
        now: Timestamp,
    ) -> Result<bool, EntryError> {
        let key = (player_id, event.id);
        let result = match (self.parts.arm)(player_id, event.id) {
            Ok(result) => result,
            Err(error) if error.is_expected() => {
                tracing::warn!(target: TARGET, "player {player_id}: TCG+ event {} not armed by a rule: {error}", event.id);
                locked(&self.asked).failed.insert(key, now);
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        locked(&self.asked).failed.remove(&key);
        let why = match result {
            None => {
                tracing::info!(target: TARGET, "player {player_id} armed for TCG+ event {} by a rule", event.id);
                return Ok(true);
            }
            Some(Entering::Done(result)) if result.outcome.entered() => {
                tracing::info!(target: TARGET, "player {player_id} entered in TCG+ event {} by a rule (registration was open)", event.id);
                return Ok(true);
            }
            Some(Entering::Done(result)) => result.outcome.as_str(),
            Some(Entering::Asks(_)) => "questionnaire",
        };
        locked(&self.asked).refused.insert(key);
        tracing::info!(target: TARGET, "player {player_id}: TCG+ event {} matches a rule but can't be armed ({why})", event.id);
        Ok(false)
    }
}
