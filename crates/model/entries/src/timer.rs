/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.307348
+ Revised: 	2026/12/16 04:26:14.268932
*/

//! The automatic entries' passes over the arms, one event at a time (the Python `application/auto_entry_timer.py`,
//! run by the automatic entries' thread, `bounty-board-auto-entry`):
//!
//! - [`WARM_UP`](crate::auto_entries::WARM_UP) before the opening, the event is read again with each armed player's
//!   session (renewing it then, never at the opening second) and TCG+'s clock is measured from the answer's `Date`
//!   header. An event that changed meanwhile (cancelled, a questionnaire appeared, signed out) drops that player's
//!   arm and says why.
//! - At the opening by TCG+'s clock each armed player's entry is sent, one after another in the order armed: TCG+'s
//!   firewall answers bursts of write calls with a 403 that locks every player out. "Too early" answers are sent
//!   again a second later, at most [`FIRE_TRIES`] calls per player in all.
//! - One `AUTO_ENTRY` alert per event then says how it went for each player.
//!
//! A missed opening (app closed, PC asleep) fires once, with no warm-up, if less than
//! [`LATE_LIMIT`](crate::auto_entries::LATE_LIMIT) ago and the event hasn't started; the alert says it was late.
//! Older ones, and arms on events removed, cancelled or started, are dropped with an alert saying why. Nothing fires
//! while `allowed` says no (the licence is locked): the arms wait. The opening time is read from the database on
//! every pass, so a store check that moves it moves the firing too.

mod firing;
pub(crate) mod warm_up;

use crate::TARGET;
use crate::alert_sink::AlertSink;
use crate::auto_entries::{Armed, Dropped, MAX_SLEEP, fire_at, shifted, stale, warm_up_at};
use crate::errors::EntryError;
use crate::ports::Arming;
use crate::store_entries::StoreEntries;
use bounty_board_alerts::{AlertText, AutoEntryOutcome, Timing};
use bounty_board_core::clock::Clock;
use bounty_board_core::panics::panic_text;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{UnitOfWork, UnitOfWorkFactory};
use bounty_board_players::Players;
use bounty_board_stores::{StoreEvent, StoreEvents, TrackedStoreEvent};
use jiff::{SignedDuration, Timestamp};
use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

/// Each player's handle, by ID.
pub(crate) type Names = BTreeMap<i64, String>;

/// Whether the app may work now (it is licensed).
pub type Allowed = Arc<dyn Fn() -> bool + Send + Sync>;
/// Waits between tries; whether the app is stopping meanwhile.
pub type Sleep = Arc<dyn Fn(Duration) -> bool + Send + Sync>;

/// What the timer works with.
#[derive(Clone)]
pub struct TimerParts<F> {
    pub uow: F,
    pub entries: Arc<StoreEntries<F>>,
    pub alerts: Arc<dyn AlertSink>,
    pub clock: Arc<dyn Clock>,
    pub allowed: Allowed,
    pub sleep: Sleep,
    /// Set while the app stops.
    pub stopping: StopSignal,
}

/// What the warm-up found for an event: its opening by TCG+, and TCG+'s clock minus the PC's.
#[derive(Debug, Clone, Copy)]
struct Warm {
    opens_at: Option<Timestamp>,
    offset: SignedDuration,
}

/// The passes over the arms; one thread at a time runs them.
pub struct AutoEntryTimer<F> {
    parts: TimerParts<F>,
    warm: BTreeMap<i64, Warm>,
    /// After a pass: the earliest warm-up or entry still to come; `None` when nothing is armed.
    pub next_due: Option<Timestamp>,
}

/// One event's arms, with the players' handles.
#[derive(Clone, Copy)]
pub(crate) struct Group<'a> {
    pub(crate) event: &'a StoreEvent,
    pub(crate) arms: &'a [Armed],
    pub(crate) names: &'a Names,
}

/// What one pass reads: the arms, and when there are any, the store events and the players' handles.
struct Snapshot {
    arms: Vec<Armed>,
    events: BTreeMap<i64, TrackedStoreEvent>,
    names: Names,
}

/// What one event's pass came to: when its next step is due, and whether any arm went.
struct Pass {
    due: Option<Timestamp>,
    went: bool,
}

impl Pass {
    /// Nothing more due: the arms went (fired, dropped or gone).
    fn went() -> Self {
        Self {
            due: None,
            went: true,
        }
    }
}

impl<F> AutoEntryTimer<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents + Arming,
{
    pub fn new(parts: TimerParts<F>) -> Self {
        Self {
            parts,
            warm: BTreeMap::new(),
            next_due: None,
        }
    }

    /// One pass over every arm: warms up, fires or drops what is due. When the next pass is due, and whether any arm
    /// went (fired or dropped).
    pub fn tick(&mut self) -> Result<(Timestamp, bool), EntryError> {
        let now = self.parts.clock.now();
        let snapshot = self.read()?;
        let mut groups: Vec<(i64, Vec<Armed>)> = Vec::new();
        for arm in snapshot.arms.iter().copied() {
            match groups.iter_mut().find(|(id, _)| *id == arm.event_id) {
                Some((_, group)) => group.push(arm),
                None => groups.push((arm.event_id, vec![arm])),
            }
        }
        self.warm
            .retain(|id, _| groups.iter().any(|(event, _)| event == id));
        let (mut dues, mut changed) = (Vec::new(), false);
        for (_, group) in groups {
            if self.parts.stopping.is_set() {
                break;
            }
            let pass = self.event_pass(&snapshot, &group, now)?;
            dues.extend(pass.due);
            changed |= pass.went;
        }
        self.next_due = dues.iter().min().copied();
        let soonest = dues
            .into_iter()
            .fold(shifted(now, MAX_SLEEP), Timestamp::min);
        Ok((soonest, changed))
    }

    /// The arms, and when there are any, the store events and the players' handles.
    fn read(&self) -> Result<Snapshot, EntryError> {
        let mut work = self.parts.uow.begin()?;
        let arms = work.auto_entries().armed()?;
        if arms.is_empty() {
            let (events, names) = (BTreeMap::new(), Names::new());
            return Ok(Snapshot {
                arms,
                events,
                names,
            });
        }
        let events = work
            .store_events()
            .tracked()?
            .into_iter()
            .map(|t| (t.event.id, t))
            .collect();
        let names = work
            .players()
            .all()?
            .into_iter()
            .filter_map(|p| Some((p.id?, p.handle())))
            .collect();
        Ok(Snapshot {
            arms,
            events,
            names,
        })
    }

    /// Does what is due for one event's arms (`group`, never empty).
    fn event_pass(
        &mut self,
        snapshot: &Snapshot,
        group: &[Armed],
        now: Timestamp,
    ) -> Result<Pass, EntryError> {
        let (tracked, names) = (
            group.first().and_then(|a| snapshot.events.get(&a.event_id)),
            &snapshot.names,
        );
        let Some(tracked) = tracked else {
            // gone from the database: its arms went with it, unless it went this very moment
            self.disarm(group)?;
            return Ok(Pass::went());
        };
        let event = &tracked.event;
        let left = self.not_entered(group)?;
        let some_went = left.len() != group.len();
        let g = Group {
            event,
            arms: &left,
            names,
        };
        let warm = self.warm.get(&event.id).copied();
        let opens = opening(event, warm);
        let drop = gone(tracked).or_else(|| stale(opens, event.starts_at.timestamp(), now));
        if drop.is_some() || left.is_empty() {
            if let Some(why) = drop.filter(|_| !left.is_empty()) {
                self.drop_arms(&g, why)?;
            }
            return Ok(Pass::went());
        }
        if !(self.parts.allowed)() {
            tracing::debug!(target: TARGET, "TCG+ event {}: not licensed; its arms wait", event.id);
            return Ok(Pass {
                due: None,
                went: some_went,
            });
        }
        let pass = self.due_pass(&g, warm, now)?;
        Ok(Pass {
            went: pass.went || some_went,
            ..pass
        })
    }

    /// Fires the arms when their opening came, warms them up when that is due, else says when either is.
    fn due_pass(
        &mut self,
        g: &Group<'_>,
        warm: Option<Warm>,
        now: Timestamp,
    ) -> Result<Pass, EntryError> {
        let opens = opening(g.event, warm);
        let offset = warm.map_or(SignedDuration::ZERO, |w| w.offset);
        let timing = if warm.is_some() {
            Timing::OnTime
        } else {
            Timing::Late
        };
        let opens = match opens {
            Some(opens) if now < fire_at(opens, offset) => opens,
            _ => {
                self.fire(g, opens, timing)?;
                return Ok(Pass::went());
            }
        };
        if warm.is_none() && now >= warm_up_at(opens, offset) {
            let dropped = self.warm_up(g, now)?;
            return Ok(Pass {
                due: Some(now),
                went: dropped,
            });
        }
        let due = if warm.is_none() {
            warm_up_at(opens, offset)
        } else {
            fire_at(opens, offset)
        };
        Ok(Pass {
            due: Some(due),
            went: false,
        })
    }

    /// The arms whose player TCG+ doesn't list as entered yet; the others are disarmed (nothing left to do).
    fn not_entered(&self, group: &[Armed]) -> Result<Vec<Armed>, EntryError> {
        let (entered, left): (Vec<Armed>, Vec<Armed>) = group
            .iter()
            .partition(|a| self.parts.entries.entered(a.player_id, a.event_id) == Some(true));
        for a in &entered {
            tracing::info!(target: TARGET, "player {} is entered in TCG+ event {} already; arm removed", a.player_id, a.event_id);
        }
        self.disarm(&entered)?;
        Ok(left)
    }

    fn drop_arms(&self, g: &Group<'_>, why: Dropped) -> Result<(), EntryError> {
        let (event, group) = (g.event, g.arms);
        tracing::info!(target: TARGET, "TCG+ event {}: {} arm(s) dropped ({})", event.id, group.len(), why.as_str());
        self.disarm(group)?;
        let tr = bounty_board_i18n::shared();
        let key = format!("entry.auto_dropped_{}", why.as_str());
        let lines: Vec<String> = group
            .iter()
            .map(|a| tr.t(&key, &[("name", &handle(g.names, a))]))
            .collect();
        self.alert(g, &lines, Timing::OnTime);
        Ok(())
    }

    /// One alert about the event's arms: `lines`, one per player.
    pub(crate) fn alert(&self, g: &Group<'_>, lines: &[String], timing: Timing) {
        let (event, player_ids) = (
            g.event,
            g.arms.iter().map(|a| a.player_id).collect::<Vec<_>>(),
        );
        let outcome = AutoEntryOutcome {
            lines,
            player_ids: &player_ids,
            timing,
        };
        let alert = AlertText::shared().auto_entry(event, &outcome);
        // the entries are done either way: the alert's failure, a panic of the sink included, is logged in full
        let sent =
            panic::catch_unwind(AssertUnwindSafe(|| self.parts.alerts.dispatch(vec![alert])));
        let failure = match sent {
            Ok(Ok(())) => return,
            Ok(Err(error)) => error.to_string(),
            Err(payload) => panic_text(payload.as_ref()).to_owned(),
        };
        tracing::error!(target: TARGET, "sending the automatic entry alert for TCG+ event {} failed: {failure}", event.id);
    }

    pub(crate) fn disarm(&self, group: &[Armed]) -> Result<(), EntryError> {
        if group.is_empty() {
            return Ok(());
        }
        let mut work = self.parts.uow.begin()?;
        for a in group {
            work.auto_entries().disarm(a.player_id, a.event_id)?;
        }
        work.commit()?;
        Ok(())
    }
}

/// The event's opening: by TCG+ once warmed up, else as the database has it.
fn opening(event: &StoreEvent, warm: Option<Warm>) -> Option<Timestamp> {
    warm.map_or(event.registration_opens_at, |w| w.opens_at)
}

fn gone(tracked: &TrackedStoreEvent) -> Option<Dropped> {
    if tracked.removed_at.is_some() {
        return Some(Dropped::Removed);
    }
    tracked.event.cancelled.then_some(Dropped::Cancelled)
}

pub(crate) fn handle(names: &Names, a: &Armed) -> String {
    names
        .get(&a.player_id)
        .filter(|name| !name.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("#{}", a.player_id))
}
