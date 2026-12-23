/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.541977
+ Revised: 	2026/12/23 15:00:17.394186
*/

//! Use case: enter store events on Bandai TCG+, each saved player with their own TCG+ account (the Python
//! `application/store_entries.py`).
//!
//! Signing a player in means handing over the session token TCG+ keeps for the account (its `userToken`). Bandai
//! Namco ID only ever sends players back to its own registered pages, so the app can't receive the sign-in the usual
//! way; instead the user signs in to the TCG+ site in a sign-in window ([`SignInWindow`]) and the token is read from
//! there, or copies it over by hand from a normal browser. The token is the account's own credential and carries no
//! password. It then lives in the OS credential store under that player. When TCG+ stops accepting it, it is
//! renewed once; if that fails too, the player is signed out.
//!
//! A token names the Bandai Namco ID it belongs to, so a token already used by another saved player is refused
//! ([`EntryError::AccountTaken`]) instead of being kept twice.
//!
//! Before registering, the event's entry conditions are read from TCG+ and anything the app can't do
//! ([`entry_blocker`]) is answered without trying. Nothing is ever entered unless the user asks: by clicking a
//! player's chip, or by arming it ahead of time, which asks for the entry the moment registration opens (the
//! automatic entries, through [`StoreEntries::warm_up`] and [`StoreEntries::fire`]). When the event asks a
//! questionnaire, the first try ([`StoreEntries::enter`]) hands the questions back instead;
//! [`StoreEntries::register`] then sends the user's answers, after reading the conditions again, so answers are
//! never sent to a questionnaire that changed meanwhile.
//!
//! Which events each player has entered is read from TCG+ after signing in, after each check
//! ([`StoreEntries::refresh`]), and kept up to date after every entry or cancellation.
//!
//! A cancellation TCG+ won't take from the app (`CancelOnSite`) is done on the event's TCG+ page, shown in the same
//! window signed in as the player ([`StoreEntries::cancel_on_site`]); the entries are read again once it closes.
//!
//! TCG+ takes one entry per time slot: refused because of another entry starting within two hours
//! (`TimeClash`), the answer names that entry when it is among the store events the app has.

mod clash;
mod session;

use session::Session;

use crate::TARGET;
use crate::conditions::{EntryConditions, TcgPlusAccount, entry_blocker};
use crate::errors::EntryError;
use crate::outcome::{EntryOutcome, EntryResult};
use crate::ports::{Area, ServerClock, SignInWindow, TcgPlusAccountApi};
use crate::questionnaire::{Answer, Questionnaire, answered, missing_answers};
use bounty_board_alerts::EntryLookup;
use bounty_board_core::clock::Clock;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_players::Players;
use bounty_board_settings::SecretVault;
use bounty_board_settings::ports::{tcg_plus_account, tcg_plus_token};
use bounty_board_stores::StoreEvents;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The outside pieces the entries use: TCG+, its window and the credential store.
#[derive(Clone)]
pub struct EntryPorts {
    pub api: Arc<dyn TcgPlusAccountApi>,
    pub window: Arc<dyn SignInWindow>,
    pub vault: Arc<dyn SecretVault>,
}

/// What a click on a player's chip comes to: an outcome, or the questions the event asks first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entering {
    Done(EntryResult),
    Asks(Questionnaire),
}

/// What the sessions keep in memory, under one lock.
#[derive(Debug, Default)]
pub(crate) struct State {
    /// Signed-in players; read from the vault on first use.
    pub(crate) accounts: Option<BTreeMap<i64, TcgPlusAccount>>,
    /// Per player, held while their TCG+ session is renewed.
    pub(crate) renewing: BTreeMap<i64, Arc<Mutex<()>>>,
    /// How often each player was signed out.
    sign_outs: BTreeMap<i64, u64>,
}

/// The players' TCG+ sessions and entries.
pub struct StoreEntries<F> {
    pub(crate) ports: EntryPorts,
    pub(crate) uow: F,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) state: Mutex<State>,
    /// Per player, the events entered; missing until read from TCG+. Under a lock of its own, held for an instant:
    /// the window reads it as it draws, and `state` is held while the vault is read.
    entered: Mutex<BTreeMap<i64, BTreeSet<i64>>>,
}

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<F> StoreEntries<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents,
{
    pub fn new(ports: EntryPorts, uow: F, clock: Arc<dyn Clock>) -> Self {
        Self {
            ports,
            uow,
            clock,
            state: Mutex::default(),
            entered: Mutex::default(),
        }
    }

    // ------------------------------------------------------------- accounts

    /// Signed-in saved players and their accounts.
    pub fn accounts(&self) -> Result<BTreeMap<i64, TcgPlusAccount>, EntryError> {
        if self.state().accounts.is_none() {
            let ids: Vec<i64> = {
                let mut work = self.uow.begin()?;
                work.players().all()?.iter().filter_map(|p| p.id).collect()
            };
            // read under the lock: a sign-in or sign-out on another thread meanwhile can't be lost
            let mut state = self.state();
            if state.accounts.is_none() {
                state.accounts = Some(self.read_accounts(&ids)?);
            }
        }
        Ok(self.state().accounts.clone().unwrap_or_default())
    }

    fn read_accounts(&self, ids: &[i64]) -> Result<BTreeMap<i64, TcgPlusAccount>, EntryError> {
        let mut found = BTreeMap::new();
        for &player_id in ids {
            if !self.ports.vault.get(&tcg_plus_token(player_id))?.is_empty() {
                let stored = self.ports.vault.get(&tcg_plus_account(player_id))?;
                found.insert(player_id, session::stored_account(&stored));
            }
        }
        Ok(found)
    }

    pub fn account(&self, player_id: i64) -> Result<Option<TcgPlusAccount>, EntryError> {
        Ok(self.accounts()?.remove(&player_id))
    }

    /// Uses a session token copied from the TCG+ site: signed out when TCG+ doesn't accept it,
    /// [`EntryError::AccountTaken`] when another player uses it, [`EntryError::SignedOutMeanwhile`] when the player was
    /// signed out (or deleted) before TCG+ answered.
    pub fn sign_in_with_token(
        &self,
        player_id: i64,
        token: &str,
    ) -> Result<TcgPlusAccount, EntryError> {
        self.sign_in(self.session(player_id), token)
    }

    fn sign_in(&self, session: Session, token: &str) -> Result<TcgPlusAccount, EntryError> {
        let token = bounty_board_core::text::strip(token);
        let account = self.ports.api.account(token)?;
        self.keep(session, token, &account)?;
        self.refresh_player(session.player_id);
        Ok(account)
    }

    /// Opens the sign-in window (centred `over` the app) and uses the token read from it; `None` when it was
    /// closed first.
    pub fn sign_in_with_window(
        &self,
        player_id: i64,
        over: Option<Area>,
    ) -> Result<Option<TcgPlusAccount>, EntryError> {
        let session = self.session(player_id);
        let Some(token) = self.ports.window.capture(over)? else {
            tracing::info!(target: TARGET, "player {player_id} not signed in: the sign-in window was closed");
            return Ok(None);
        };
        self.sign_in(session, &token).map(Some)
    }

    /// Closes the sign-in window if one is open (`sign_in_with_window` then returns `None`).
    pub fn close_sign_in_window(&self) {
        self.ports.window.close();
    }

    /// Forgets the player's session (also when the player is deleted), and whatever a call under way would bring of
    /// it: a sign-in TCG+ hasn't answered yet is not kept. Safe when not signed in.
    pub fn sign_out(&self, player_id: i64) -> Result<(), EntryError> {
        self.forget(player_id)?;
        tracing::info!(target: TARGET, "player {player_id} signed out of TCG+");
        Ok(())
    }

    // ------------------------------------------------------------- entries

    /// Whether the player has entered the event; `None` when not known (signed out, not read yet).
    pub fn entered(&self, player_id: i64, event_id: i64) -> Option<bool> {
        self.known_entries()
            .get(&player_id)
            .map(|events| events.contains(&event_id))
    }

    /// Whether any signed-in player is entered in the event; entries not read yet count as not entered.
    pub fn entered_by_anyone(&self, event_id: i64) -> bool {
        self.known_entries()
            .values()
            .any(|events| events.contains(&event_id))
    }

    /// Reads every signed-in player's entries from TCG+; whether any changed. Shaped as a background lookup:
    /// failures are logged, not returned.
    pub fn refresh(&self, stop: Option<&StopSignal>) -> bool {
        let players = match self.accounts() {
            Ok(accounts) => accounts.into_keys().collect::<Vec<_>>(),
            Err(error) => {
                tracing::error!(target: TARGET, "reading the TCG+ sessions failed: {error}");
                return false;
            }
        };
        let before = self.known_entries().clone();
        // one player after another on purpose: TCG+'s firewall answers bursts of calls with a 403 that locks every
        // player out for a while, and it is one quick call per player (side by side with the other lookups anyway)
        for player_id in players {
            if stop.is_some_and(StopSignal::is_set) {
                break;
            }
            self.refresh_player(player_id);
        }
        *self.known_entries() != before
    }

    /// A click on the player's chip: enters the player, or, when the event asks a questionnaire first, hands its
    /// questions back (to answer, then [`StoreEntries::register`]). As `register` otherwise.
    pub fn enter(&self, player_id: i64, event_id: i64) -> Result<Entering, EntryError> {
        match self.prepare(player_id, event_id)? {
            Entering::Asks(questions) if !questions.questions.is_empty() => {
                let count = questions.questions.len();
                tracing::info!(target: TARGET, "player {player_id}, TCG+ event {event_id}: {count} question(s) to answer");
                Ok(Entering::Asks(questions))
            }
            Entering::Asks(_) => Ok(Entering::Done(self.send(player_id, event_id, &[])?)),
            done @ Entering::Done(_) => Ok(done),
        }
    }

    /// Enters the player with these answers to the event's questionnaire, unless the event's conditions say the
    /// app can't, a required question is left unanswered (`MissingAnswers`), or TCG+ already lists the entry (read
    /// first when the player's entries aren't known yet, as right after the app starts). Answers to questions the
    /// event no longer asks are dropped.
    pub fn register(
        &self,
        player_id: i64,
        event_id: i64,
        answers: &[Answer],
    ) -> Result<EntryResult, EntryError> {
        let asked = match self.prepare(player_id, event_id)? {
            Entering::Done(result) => return Ok(result),
            Entering::Asks(asked) => asked,
        };
        // against the question as asked now: its options may differ
        let given: Vec<Answer> = answers
            .iter()
            .filter_map(|a| {
                let question = asked.questions.iter().find(|q| q.id == a.question.id)?;
                Some(Answer::new(question.clone(), a.values.clone()))
            })
            .filter(answered)
            .collect();
        let missing = missing_answers(&asked.questions, &given).len();
        if missing > 0 {
            tracing::info!(target: TARGET, "player {player_id} not entered in TCG+ event {event_id}: {missing} required question(s) unanswered");
            return Ok(EntryResult::new(EntryOutcome::MissingAnswers));
        }
        self.send(player_id, event_id, &given)
    }

    /// Reads the event's entry conditions with the player's session, renewing it now if TCG+ turned it down, so
    /// no renewal is left for the opening second.
    pub fn warm_up(&self, player_id: i64, event_id: i64) -> Result<EntryConditions, EntryError> {
        // Before the conditions, whose answer the entry is timed by.
        if let Err(error) = self.ports.api.prepare() {
            // The entry reads it then: later, but still sent.
            tracing::warn!(target: TARGET, "TCG+ event {event_id}'s entry could not be prepared: {error}");
        }
        self.call(player_id, |token| {
            self.ports.api.conditions(token, event_id)
        })
    }

    /// TCG+'s time by its last answer on this thread, and the PC's UTC time when it arrived.
    pub fn server_clock(&self) -> Option<ServerClock> {
        self.ports.api.server_clock()
    }

    /// Sends the entry and nothing else: the conditions were read at `warm_up`, and every call saved at the
    /// opening second is time won. `AlreadyEntered` without a call when TCG+ already lists the entry.
    pub fn fire(&self, player_id: i64, event_id: i64) -> Result<EntryResult, EntryError> {
        if self.entered(player_id, event_id) == Some(true) {
            return Ok(EntryResult::new(EntryOutcome::AlreadyEntered));
        }
        self.send(player_id, event_id, &[])
    }

    /// Withdraws the player from the event.
    pub fn cancel(&self, player_id: i64, event_id: i64) -> Result<EntryResult, EntryError> {
        let session = self.session(player_id);
        let result = self.call(player_id, |token| self.ports.api.cancel(token, event_id))?;
        tracing::info!(target: TARGET, "player {player_id}, TCG+ event {event_id}: {} {}", result.outcome, result.detail);
        if matches!(
            result.outcome,
            EntryOutcome::Cancelled | EntryOutcome::NotEntered
        ) {
            self.mark(session, event_id, Mark::Out);
        }
        Ok(result)
    }

    /// For a cancel TCG+ won't take from the app (`CancelOnSite`): shows the event's TCG+ page `url` in the TCG+
    /// window (centred `over` the app), signed in as the player, for the user to cancel there; once it closes,
    /// reads from TCG+ whether the entry is gone (`Cancelled` or `StillEntered`).
    #[expect(
        clippy::too_many_arguments,
        reason = "the player, the event, its page and where the window opens: four things the caller has apart"
    )]
    pub fn cancel_on_site(
        &self,
        player_id: i64,
        event_id: i64,
        url: &str,
        over: Option<Area>,
    ) -> Result<EntryResult, EntryError> {
        let session = self.session(player_id);
        let token = self.ports.vault.get(&tcg_plus_token(player_id))?;
        if token.is_empty() {
            return Err(EntryError::signed_out(format!(
                "player {player_id} is not signed in to TCG+"
            )));
        }
        let held = self.ports.window.visit(&token, url, over)?;
        if let Some(held) = held.filter(|held| !held.is_empty() && *held != token) {
            match self.is_their_account(player_id, &held) {
                Ok(true) => {
                    self.put_token(session, &held)?;
                    tracing::info!(target: TARGET, "player {player_id}'s TCG+ session was renewed in the TCG+ window");
                }
                Ok(false) => {
                    tracing::warn!(target: TARGET, "the TCG+ window was left signed in to another account than player {player_id}'s: not kept");
                }
                // What was cancelled is still to be read, with the session they had.
                Err(error) => {
                    tracing::warn!(target: TARGET, "whose session the TCG+ window held can't be told, so it isn't kept: {error}");
                }
            }
        }
        let entered = self.call(player_id, |token| self.ports.api.entered(token))?;
        let outcome = if entered.contains(&event_id) {
            EntryOutcome::StillEntered
        } else {
            EntryOutcome::Cancelled
        };
        self.learn(session, entered);
        tracing::info!(target: TARGET, "player {player_id}, TCG+ event {event_id}, after the TCG+ window: {outcome}");
        Ok(EntryResult::new(outcome))
    }

    // ------------------------------------------------------------- internals

    /// Whether `token` is a session of the TCG+ account the player signed in with: someone can sign in as another in
    /// the TCG+ window, and the player's entries must never go to that account.
    fn is_their_account(&self, player_id: i64, token: &str) -> Result<bool, EntryError> {
        let accounts = self.accounts()?;
        let Some(theirs) = accounts
            .get(&player_id)
            .filter(|a| !a.account_id.is_empty())
        else {
            return Ok(true); // kept without its id: nothing to compare
        };
        Ok(self.ports.api.account(token)?.account_id == theirs.account_id)
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        locked(&self.state)
    }

    /// Where the player's session stands now, for what a call that begins now brings.
    fn session(&self, player_id: i64) -> Session {
        self.state().session(player_id)
    }

    /// The entries as last read from TCG+, by player.
    pub(crate) fn known_entries(&self) -> MutexGuard<'_, BTreeMap<i64, BTreeSet<i64>>> {
        locked(&self.entered)
    }

    /// Before entering: why not (already entered, or the event's conditions), else what the event asks.
    fn prepare(&self, player_id: i64, event_id: i64) -> Result<Entering, EntryError> {
        if self.entered(player_id, event_id).is_none() {
            let session = self.session(player_id);
            let entered = self.call(player_id, |token| self.ports.api.entered(token))?;
            let already = entered.contains(&event_id);
            self.learn(session, entered);
            if already {
                tracing::info!(target: TARGET, "player {player_id} is already entered in TCG+ event {event_id}; not entered again");
                return Ok(Entering::Done(EntryResult::new(
                    EntryOutcome::AlreadyEntered,
                )));
            }
        }
        let conditions = self.call(player_id, |token| {
            self.ports.api.conditions(token, event_id)
        })?;
        if let Some(blocked) = entry_blocker(&conditions, self.clock.now()) {
            tracing::info!(target: TARGET, "player {player_id} not entered in TCG+ event {event_id}: {}", blocked.outcome);
            return Ok(Entering::Done(blocked));
        }
        Ok(Entering::Asks(conditions.questionnaire))
    }

    /// Enters the player on TCG+ with these answers (counted in the log, never written there).
    fn send(
        &self,
        player_id: i64,
        event_id: i64,
        answers: &[Answer],
    ) -> Result<EntryResult, EntryError> {
        let session = self.session(player_id);
        let result = self.call(player_id, |token| {
            self.ports.api.register(token, event_id, answers)
        })?;
        tracing::info!(
            target: TARGET,
            "player {player_id}, TCG+ event {event_id}, {} answer(s): {} {}",
            answers.len(),
            result.outcome,
            result.detail
        );
        if result.outcome.entered() {
            self.mark(session, event_id, Mark::In);
        }
        if result.outcome == EntryOutcome::TimeClash {
            return self.clash(player_id, event_id);
        }
        Ok(result)
    }
}

/// Whether an event is marked entered or not for a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    In,
    Out,
}

impl<F> EntryLookup for StoreEntries<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents,
{
    fn entered(&self, player_id: i64, event_id: i64) -> Option<bool> {
        Self::entered(self, player_id, event_id)
    }
}
