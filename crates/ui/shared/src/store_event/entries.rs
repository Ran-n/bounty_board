/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:18.945140
+ Revised: 	2026/12/23 15:00:29.033202
*/

//! Entering store events from the app: what a click on a player's chip, on "Cancel entry" or on Register starts. What
//! each event's row shows meanwhile is the model's [`EntryDesk`]; how it is drawn is in `entries_drawn`, what is typed in
//! a questionnaire in `questions`, and what TCG+ answers in `requests`.

use super::{
    Services,
    requests::{Asked, Then},
};
use crate::{fields::TextInput, messages::FailureNotice};
use bounty_board_core::failures::{Source, failure_text};
use bounty_board_entries::{Entering, EntryDesk, EntryPlayers, Slot};
use bounty_board_players::Player;
use bounty_board_stores::StoreEvent;
use gpui::{AnyWindowHandle, App, Context, Entity, EventEmitter, Window};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    sync::Arc,
};

/// What the entries ask of the tab that draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryAsk {
    /// Who is signed in changed: read the tab's data again.
    Reread,
}

/// The entries of one tab's store events.
pub struct EntryActions {
    pub(super) services: Services,
    pub(super) window: AnyWindowHandle,
    pub(super) desk: EntryDesk,
    /// The field of each questionnaire that shows a text or a number question.
    pub(super) fields: BTreeMap<Slot, Entity<TextInput>>,
    /// Whose weekly rule is being saved, from which event.
    pub(super) saving_habits: BTreeSet<Slot>,
    vault_notice: FailureNotice,
    /// The credential store couldn't be read: who is signed in isn't known.
    unknown: bool,
}

impl EventEmitter<EntryAsk> for EntryActions {}

/// Who is entered where: what an answer is told with.
#[derive(Clone)]
pub(super) struct Who {
    pub(super) slot: Slot,
    pub(super) name: String,
    pub(super) event: Arc<StoreEvent>,
}

impl EntryActions {
    /// Made with the tab's window, which the TCG+ window opens over.
    pub fn new(services: Services, window: &Window, _: &mut Context<Self>) -> Self {
        Self {
            services,
            window: window.window_handle(),
            desk: EntryDesk::default(),
            fields: BTreeMap::new(),
            saving_habits: BTreeSet::new(),
            vault_notice: FailureNotice::default(),
            unknown: false,
        }
    }

    /// Show who is signed in, as the tab read it ([`super::EntryData::signed_in_players`], in its own loader).
    pub fn apply(&mut self, found: EntryPlayers, cx: &mut Context<Self>) {
        self.unknown = found.vault_error.is_some();
        match &found.vault_error {
            None => self.vault_notice.succeeded(),
            Some(error) => {
                let why = failure_text(error, Source::TcgPlus);
                self.vault_notice.failed(why, cx);
            }
        }
        self.desk.set_players(found.players);
        cx.notify();
    }

    /// Players signed in to TCG+, in the Players tab's order.
    pub fn players(&self) -> &[Player] {
        self.desk.players()
    }

    /// Whether who is signed in couldn't be read, so a player missing from [`Self::players`] may still be.
    pub fn players_unknown(&self) -> bool {
        self.unknown
    }

    /// Whether any of these players is entered in the event on TCG+; not read yet counts as not entered.
    pub fn entered_by(&self, event_id: i64, player_ids: &BTreeSet<i64>) -> bool {
        let is_in = |id: &i64| self.services.entries.is_entered(Slot::new(event_id, *id));
        player_ids.iter().any(|id| is_in(id) == Some(true))
    }

    // ------------------------------------------------------------- what is clicked

    pub(super) fn enter(&mut self, who: &Who, cx: &mut Context<Self>) {
        let (slot, entries) = (who.slot, Arc::clone(&self.services.entries));
        let work = move || entries.enter(slot.player_id, slot.event_id).map(Some);
        self.request(asked(who, request_label(slot), Then::Nothing), work, cx);
    }

    /// Arm the player to be entered at the opening; the event is read from TCG+ first.
    pub(super) fn arm(&mut self, who: &Who, cx: &mut Context<Self>) {
        let (slot, entries) = (who.slot, Arc::clone(&self.services.entries));
        let work = move || entries.arm(slot.player_id, slot.event_id);
        let label = alarm_label("arming", slot);
        self.request(asked(who, label, Then::Nothing), work, cx);
    }

    pub(super) fn disarm(&mut self, who: &Who, cx: &mut Context<Self>) {
        let (slot, entries) = (who.slot, Arc::clone(&self.services.entries));
        let work = move || {
            let disarmed = entries.disarm(slot.player_id, slot.event_id);
            disarmed.map(|()| None)
        };
        let label = alarm_label("disarming", slot);
        self.request(asked(who, label, Then::Nothing), work, cx);
    }

    pub(super) fn ask_to_withdraw(&mut self, slot: Slot, cx: &mut Context<Self>) {
        self.desk.ask_to_withdraw(slot);
        self.forget_fields();
        cx.notify();
    }

    pub(super) fn keep(&mut self, slot: Slot, cx: &mut Context<Self>) {
        self.desk.stop_asking(slot);
        cx.notify();
    }

    pub(super) fn withdraw(&mut self, who: &Who, cx: &mut Context<Self>) {
        let (slot, entries) = (who.slot, Arc::clone(&self.services.entries));
        self.desk.stop_asking(slot);
        let work = move || {
            let answer = entries.cancel(slot.player_id, slot.event_id);
            answer.map(|result| Some(Entering::Done(result)))
        };
        self.request(asked(who, request_label(slot), Then::OpenWindow), work, cx);
    }

    pub(super) fn submit(&mut self, who: &Who, cx: &mut Context<Self>) {
        let slot = who.slot;
        let Some(form) = self.desk.form(slot).filter(|form| form.is_ready()) else {
            return;
        };
        let (answers, entries) = (form.answers(), Arc::clone(&self.services.entries));
        let work = move || {
            let answer = entries.register(slot.player_id, slot.event_id, &answers);
            answer.map(|result| Some(Entering::Done(result)))
        };
        self.request(asked(who, request_label(slot), Then::DropAnswers), work, cx);
    }
}

fn asked(who: &Who, label: String, then: Then) -> Asked {
    let who = who.clone();
    Asked { who, label, then }
}

fn request_label(slot: Slot) -> String {
    let Slot {
        event_id,
        player_id,
    } = slot;
    format!("TCG+ request for player {player_id}, event {event_id}")
}

fn alarm_label(what: &str, slot: Slot) -> String {
    let Slot {
        event_id,
        player_id,
    } = slot;
    format!("{what} player {player_id}, TCG+ event {event_id}")
}

/// `act` on the entries, with `who`, for a control's click.
pub(super) fn acts<E: ?Sized + 'static>(
    who: &Rc<Who>,
    cx: &Context<EntryActions>,
    act: impl Fn(&mut EntryActions, &Who, &mut Context<EntryActions>) + 'static,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    let who = Rc::clone(who);
    cx.listener(move |this, _: &E, _, cx| act(this, &who, cx))
}
