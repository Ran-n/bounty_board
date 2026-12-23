/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.258249
+ Revised: 	2026/12/16 04:26:14.293963
*/

//! The firing at the opening: each armed player's entry sent one after another, "too early" ones again a second
//! later, and one alert saying how it went for each.

use super::{AutoEntryTimer, Group, handle};
use crate::TARGET;
use crate::auto_entries::{Armed, FIRE_TRIES, RETRY_GAP, retry_worthy};
use crate::entry_text::{outcome_text, problem_text};
use crate::errors::EntryError;
use crate::outcome::{EntryOutcome, EntryResult};
use crate::ports::Arming;
use bounty_board_alerts::Timing;
use bounty_board_core::panics::panic_text;
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_players::Players;
use bounty_board_stores::{StoreEvent, StoreEvents};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::time::{Duration, Instant};

/// One player's last answer at the opening.
type Sent = Result<EntryResult, EntryError>;

impl<F> AutoEntryTimer<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents + Arming,
{
    /// Sends each armed player's entry, one after another; "too early" ones again a second later. Stopped
    /// meanwhile, the arms stay: they fire late next time, if still in time.
    pub(super) fn fire(
        &self,
        g: &Group<'_>,
        opens: Option<Timestamp>,
        timing: Timing,
    ) -> Result<(), EntryError> {
        let (event, group, names) = (g.event, g.arms, g.names);
        let tries = if timing == Timing::Late {
            1
        } else {
            FIRE_TRIES
        };
        let mut last: BTreeMap<i64, Sent> = BTreeMap::new();
        let mut pending: Vec<Armed> = group.to_vec();
        for attempt in 1..=tries {
            let mut again = Vec::new();
            for a in &pending {
                if self.parts.stopping.is_set() {
                    return Ok(());
                }
                let sent = self.send(a, attempt);
                let now = self.parts.clock.now();
                let since = now.duration_since(opens.unwrap_or(now));
                if sent.as_ref().is_ok_and(|r| retry_worthy(r.outcome, since)) {
                    again.push(*a);
                }
                last.insert(a.player_id, sent);
            }
            pending = again;
            if pending.is_empty() || attempt == tries {
                break;
            }
            if (self.parts.sleep)(retry_gap()) {
                return Ok(());
            }
        }
        self.disarm(group)?;
        let lines: Vec<String> = group
            .iter()
            .filter_map(|a| Some(line(last.get(&a.player_id)?, &handle(names, a), event)))
            .collect();
        self.alert(g, &lines, timing);
        Ok(())
    }

    fn send(&self, a: &Armed, attempt: u32) -> Sent {
        let started = Instant::now();
        // a bug for one player (a panic) is reported in the alert like any other: the next player still fires
        let fired = panic::catch_unwind(AssertUnwindSafe(|| {
            self.parts.entries.fire(a.player_id, a.event_id)
        }));
        let sent = fired.unwrap_or_else(|panicked| {
            Err(EntryError::Panicked(panic_text(&*panicked).to_owned()))
        });
        match &sent {
            Ok(result) => {
                let ms = started.elapsed().as_millis();
                tracing::info!(target: TARGET, "automatic entry: player {}, TCG+ event {}, try {attempt}: {} {} ({ms} ms)", a.player_id, a.event_id, result.outcome, result.detail);
            }
            Err(error) if error.is_expected() => {
                tracing::warn!(target: TARGET, "automatic entry of player {} in TCG+ event {} failed: {error}", a.player_id, a.event_id);
            }
            // reported in the alert as a bug; the next player still fires
            Err(error) => {
                tracing::error!(target: TARGET, "automatic entry of player {} in TCG+ event {} failed: {error:?}", a.player_id, a.event_id);
            }
        }
        sent
    }
}

fn retry_gap() -> Duration {
    RETRY_GAP.unsigned_abs()
}

/// One player's line in the alert.
fn line(sent: &Sent, name: &str, event: &StoreEvent) -> String {
    let tr = bounty_board_i18n::shared();
    match sent {
        Err(error) => problem_text(error, name),
        Ok(result) => match result.outcome {
            EntryOutcome::Registered | EntryOutcome::AlreadyEntered => {
                tr.t("entry.auto_entered", &[("name", &name)])
            }
            EntryOutcome::Waitlisted => tr.t("entry.auto_waitlisted", &[("name", &name)]),
            _ => outcome_text(result, name, event),
        },
    }
}
