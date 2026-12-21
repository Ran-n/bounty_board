/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:11.877291
+ Revised: 	2026/12/20 15:29:11.877291
*/

//! What a player's chip in a store event's entry row shows (the Python `ui/views/entry_chips.py`).
//!
//! Not entered reads as a button ("+ name"), entered as a status ("name registered"). Before registration opens, the
//! chip is an alarm instead: not armed yet, or armed with the opening time ("name · Sat 10:00"). A request under way
//! keeps the look, says "name…" and takes no click meanwhile.

use crate::desk::Slot;
use bounty_board_i18n::Translator;
use bounty_board_players::Player;
use bounty_board_stores::{StoreEvent, page_text::moment_text};
use jiff::{Timestamp, tz::TimeZone};

/// What a click on the chip does, and so how it looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipLook {
    /// Enters the player now.
    Enter,
    /// The player is in: asks before withdrawing them.
    Entered,
    /// Before the opening: arms the player to be entered then.
    Arm,
    /// Armed: disarms the player.
    Armed,
}

impl ChipLook {
    /// Whether the chip is filled: the player is in, or will be.
    pub fn is_on(self) -> bool {
        matches!(self, Self::Entered | Self::Armed)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Entered => "entered",
            Self::Arm => "arm",
            Self::Armed => "armed",
        }
    }
}

/// One player's chip, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerChip {
    pub slot: Slot,
    pub look: ChipLook,
    /// A request for the player is under way: a progress mark, and no click.
    pub busy: bool,
    pub text: String,
    pub hint: String,
}

/// The state a chip is in, before it is worded.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChipState {
    pub slot: Slot,
    pub look: ChipLook,
    pub busy: bool,
    /// When registration opens, for the alarms.
    pub opens: Option<Timestamp>,
}

impl ChipState {
    pub(crate) fn worded(self, player: &Player, tr: &Translator, zone: &TimeZone) -> PlayerChip {
        let name = player.handle();
        let opens = self.opens.map_or_else(String::new, |opens| {
            moment_text(tr, zone, opens, "weekday_day_month_time")
        });
        let say = |key: &str| tr.t(key, &[("name", &name), ("when", &opens)]);
        let (text, hint) = match self.look {
            ChipLook::Enter => (name.clone(), say("entry.register_player")),
            ChipLook::Entered => (say("entry.registered_chip"), say("entry.cancel_tip")),
            ChipLook::Arm => (name.clone(), say("entry.arm_tip")),
            ChipLook::Armed => (say("entry.armed_chip"), say("entry.armed_tip")),
        };
        PlayerChip {
            slot: self.slot,
            look: self.look,
            busy: self.busy,
            text: if self.busy {
                say("entry.working")
            } else {
                text
            },
            hint,
        }
    }
}

/// "Enter *name* here every *weekday*", the weekday being the event's on the store's own clock.
pub fn habit_text(tr: &Translator, handle: &str, event: &StoreEvent) -> String {
    let days = tr.t("date.weekdays", &[]);
    let at = event.starts_at.weekday().to_monday_zero_offset();
    let day = days
        .split(',')
        .nth(usize::from(at.unsigned_abs()))
        .unwrap_or_default();
    tr.t("store.enter_every", &[("name", &handle), ("day", &day)])
}
