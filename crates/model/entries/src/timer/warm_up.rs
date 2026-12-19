/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.282963
+ Revised: 	2026/12/16 04:26:14.318530
*/

//! The warm-up before an opening: the event read once more with each armed player's session, TCG+'s clock
//! measured, and the arms the event no longer allows dropped.

use super::{AutoEntryTimer, Group, Warm, handle};
use crate::TARGET;
use crate::auto_entries::{Armed, arm_refusal, clock_offset};
use crate::conditions::entry_blocker;
use crate::entry_text::outcome_text;
use crate::errors::EntryError;
use crate::ports::Arming;
use bounty_board_alerts::Timing;
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_players::Players;
use bounty_board_stores::StoreEvents;
use jiff::{SignedDuration, Timestamp};

impl<F> AutoEntryTimer<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents + Arming,
{
    /// Reads the event once more for each armed player and measures TCG+'s clock; whether any arm was dropped.
    pub(super) fn warm_up(&mut self, g: &Group<'_>, now: Timestamp) -> Result<bool, EntryError> {
        let event = g.event;
        let mut found = Found {
            now,
            offset: None,
            opens: event.registration_opens_at,
            dropped: Vec::new(),
        };
        for a in g.arms {
            self.warm_up_one(g, a, &mut found)?;
        }
        let Found {
            offset,
            opens,
            dropped,
            ..
        } = found;
        match offset {
            None => {
                tracing::warn!(target: TARGET, "TCG+ event {}: TCG+ gave no clock; entering by the PC's clock", event.id)
            }
            Some(offset) => {
                tracing::info!(target: TARGET, "TCG+ event {} warmed up: TCG+'s clock is {:+} ms off the PC's", event.id, whole_ms(offset))
            }
        }
        self.warm.insert(
            event.id,
            Warm {
                opens_at: opens,
                offset: offset.unwrap_or(SignedDuration::ZERO),
            },
        );
        if dropped.is_empty() {
            return Ok(false);
        }
        let arms: Vec<Armed> = dropped.iter().map(|(a, _)| *a).collect();
        self.disarm(&arms)?;
        let lines: Vec<String> = dropped.into_iter().map(|(_, line)| line).collect();
        let dropped = Group { arms: &arms, ..*g };
        self.alert(&dropped, &lines, Timing::OnTime);
        Ok(true)
    }

    /// Reads the event with one player's session.
    fn warm_up_one(&self, g: &Group<'_>, a: &Armed, found: &mut Found) -> Result<(), EntryError> {
        let (event, name) = (g.event, handle(g.names, a));
        let conditions = match self.parts.entries.warm_up(a.player_id, event.id) {
            Ok(conditions) => conditions,
            Err(error) if error.is_signed_out() => {
                let tr = bounty_board_i18n::shared();
                found
                    .dropped
                    .push((*a, tr.t("entry.auto_signed_out", &[("name", &name)])));
                return Ok(());
            }
            Err(error) => {
                // the opening may still work: the entry call reports it then; anything else is a bug
                let error = error.expected()?;
                tracing::warn!(target: TARGET, "warming up player {} for TCG+ event {} failed: {error}", a.player_id, event.id);
                return Ok(());
            }
        };
        if found.offset.is_none() {
            found.offset = self
                .parts
                .entries
                .server_clock()
                .map(|clock| clock_offset(clock.server, clock.received));
        }
        if let Some(moved) = conditions.opens_at.filter(|at| Some(*at) != found.opens) {
            let stored = found
                .opens
                .map_or_else(|| "None".to_owned(), |at| at.to_string());
            tracing::info!(target: TARGET, "TCG+ event {} opens at {moved} by TCG+, not {stored} as stored", event.id);
            found.opens = Some(moved);
        }
        let refusal = entry_blocker(&conditions, found.now)
            .and_then(|blocked| arm_refusal(&conditions, &blocked));
        if let Some(refusal) = refusal {
            found
                .dropped
                .push((*a, outcome_text(&refusal, &name, event)));
        }
        Ok(())
    }
}

/// What the warm-up found so far: TCG+'s clock, its opening, and the arms to drop with their lines.
struct Found {
    now: Timestamp,
    offset: Option<SignedDuration>,
    opens: Option<Timestamp>,
    dropped: Vec<(Armed, String)>,
}

/// `offset` in whole milliseconds as Python's `_ms` gives them: `round(total_seconds() * 1000)`, the same float
/// steps (so a half that the float puts off the tie goes the same way) and a half rounded to the even one.
pub(crate) fn whole_ms(offset: SignedDuration) -> i64 {
    let seconds = offset.as_micros() as f64 / 1e6;
    (seconds * 1000.0).round_ties_even() as i64
}
