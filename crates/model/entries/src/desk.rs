/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:12.333413
+ Revised: 	2026/12/20 15:29:12.333413
*/

//! What a tab keeps of the entries under way on its store events, and what each event's entry row shows (the state of
//! the Python `ui/views/store_entry.py`): who is signed in, which chip was clicked once, the questionnaire being
//! answered, and whose request is under way. An event shows one thing at a time: its players' chips, the question
//! whether to withdraw one of them, or the questionnaire of one.

use crate::chips::{ChipLook, ChipState, PlayerChip};
use crate::form::Form;
use crate::questionnaire::Questionnaire;
use bounty_board_core::enlarged::{Moved, Turn};
use bounty_board_i18n::Translator;
use bounty_board_players::Player;
use bounty_board_stores::Listed;
use jiff::tz::TimeZone;
use std::collections::{BTreeMap, BTreeSet};

/// One player at one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot {
    pub event_id: i64,
    pub player_id: i64,
}

impl Slot {
    pub fn new(event_id: i64, player_id: i64) -> Self {
        Self {
            event_id,
            player_id,
        }
    }
}

/// What the chips ask of the entries as they are drawn: both answer from memory.
pub trait Lookups {
    /// Whether the player is entered in the event on TCG+; `None` when not read yet.
    fn is_entered(&self, slot: Slot) -> Option<bool>;
    /// Whether the player is armed to be entered when registration opens.
    fn is_armed(&self, slot: Slot) -> bool;
}

/// What the entry row of an event shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryRow {
    /// The event can't be entered any more.
    Nothing,
    /// Nobody is signed in to TCG+: a Register button that says where to sign in.
    SignInFirst,
    Chips(Vec<PlayerChip>),
    /// Whether to withdraw the player, asked in place.
    Confirm {
        slot: Slot,
        name: String,
        busy: bool,
    },
    /// The player's questionnaire ([`EntryDesk::form`]).
    Asks {
        slot: Slot,
        name: String,
        busy: bool,
    },
}

/// The entries under way on one tab.
#[derive(Debug, Default)]
pub struct EntryDesk {
    /// Saved players signed in to TCG+, in the Players tab's order.
    players: Vec<Player>,
    /// Entries whose chip was clicked once: the next click withdraws. One per event.
    confirming: BTreeSet<Slot>,
    /// Entries waiting for the event's questionnaire to be answered. One per event.
    answering: BTreeMap<Slot, Form>,
    busy: BTreeSet<Slot>,
}

impl EntryDesk {
    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn set_players(&mut self, players: Vec<Player>) {
        self.players = players;
    }

    /// The signed-in player of `slot`.
    pub fn player(&self, slot: Slot) -> Option<&Player> {
        let is = |player: &&Player| player.id == Some(slot.player_id);
        self.players.iter().find(is)
    }

    /// What the row of `listed` shows, in `tr`'s language and on `zone`'s clock.
    pub fn row(
        &self,
        listed: &Listed<'_>,
        lookups: &dyn Lookups,
        (tr, zone): (&Translator, &TimeZone),
    ) -> EntryRow {
        if !listed.can_be_entered() {
            return EntryRow::Nothing;
        }
        if self.players.is_empty() {
            return EntryRow::SignInFirst;
        }
        let slots = self.slots(listed.event.id);
        let named = |(slot, player): (Slot, &Player)| (slot, player.handle(), self.is_busy(slot));
        let confirming = slots
            .iter()
            .find(|(slot, _)| self.confirming.contains(slot));
        if let Some((slot, name, busy)) = confirming.copied().map(named) {
            return EntryRow::Confirm { slot, name, busy };
        }
        let answering = slots
            .iter()
            .find(|(slot, _)| self.answering.contains_key(slot));
        if let Some((slot, name, busy)) = answering.copied().map(named) {
            return EntryRow::Asks { slot, name, busy };
        }
        let chips = slots.into_iter().map(|(slot, player)| {
            let state = self.chip(slot, listed, lookups);
            state.worded(player, tr, zone)
        });
        EntryRow::Chips(chips.collect())
    }

    /// The signed-in players at the event, in order.
    fn slots(&self, event_id: i64) -> Vec<(Slot, &Player)> {
        let slot = |player: &Player| player.id.map(|id| Slot::new(event_id, id));
        let players = self.players.iter();
        players
            .filter_map(|player| Some((slot(player)?, player)))
            .collect()
    }

    fn chip(&self, slot: Slot, listed: &Listed<'_>, lookups: &dyn Lookups) -> ChipState {
        let opens = listed.event.registration_opens_at;
        let opens = opens.filter(|opens| *opens > listed.now);
        // not read yet looks like not entered
        let look = if lookups.is_entered(slot) == Some(true) {
            ChipLook::Entered
        } else if opens.is_none() {
            ChipLook::Enter
        } else if lookups.is_armed(slot) {
            ChipLook::Armed
        } else {
            ChipLook::Arm
        };
        ChipState {
            slot,
            look,
            busy: self.is_busy(slot),
            opens,
        }
    }

    // ------------------------------------------------------------- requests

    pub fn is_busy(&self, slot: Slot) -> bool {
        self.busy.contains(&slot)
    }

    /// A request for the player starts; `false` when one is under way, and none may follow it.
    pub fn start(&mut self, slot: Slot) -> bool {
        self.busy.insert(slot)
    }

    pub fn finish(&mut self, slot: Slot) {
        self.busy.remove(&slot);
    }

    // ------------------------------------------------------------- withdrawing

    /// The chip of a player who is in was clicked: ask, in place of the event's chips.
    pub fn ask_to_withdraw(&mut self, slot: Slot) {
        self.clear(slot.event_id);
        self.confirming.insert(slot);
    }

    /// The entry stays, or is being withdrawn: the chips again.
    pub fn stop_asking(&mut self, slot: Slot) {
        self.confirming.remove(&slot);
    }

    // ------------------------------------------------------------- questionnaires

    /// Show the questionnaire in place of the event's chips, nothing answered.
    pub fn answer(&mut self, slot: Slot, questionnaire: Questionnaire) {
        self.clear(slot.event_id);
        self.answering.insert(slot, Form::new(questionnaire));
    }

    pub fn form(&self, slot: Slot) -> Option<&Form> {
        self.answering.get(&slot)
    }

    /// The form, to change an answer; none while it is being sent.
    pub fn form_to_fill(&mut self, slot: Slot) -> Option<&mut Form> {
        if self.is_busy(slot) {
            return None;
        }
        self.answering.get_mut(&slot)
    }

    /// Show another question; none while the answers are being sent, or past the ends.
    pub fn go(&mut self, slot: Slot, turn: Turn) -> Moved {
        let Some(form) = self.form_to_fill(slot) else {
            return Moved::No;
        };
        let moved = form.go(turn);
        if moved == Moved::Yes {
            let (step, total) = form.place();
            tracing::debug!(
                target: crate::TARGET,
                "questionnaire step {step} of {total} for player {}, event {}",
                slot.player_id,
                slot.event_id
            );
        }
        moved
    }

    /// The questionnaire goes, its answers with it.
    pub fn drop_answers(&mut self, slot: Slot) {
        self.answering.remove(&slot);
    }

    /// Nothing is asked about the event any more.
    fn clear(&mut self, event_id: i64) {
        self.confirming.retain(|slot| slot.event_id != event_id);
        self.answering.retain(|slot, _| slot.event_id != event_id);
    }
}
