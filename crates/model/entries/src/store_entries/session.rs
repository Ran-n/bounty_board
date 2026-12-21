/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.516815
+ Revised: 	2026/12/20 17:14:08.043666
*/

//! The players' TCG+ sessions: a call with the player's token, renewed once when TCG+ turns it down (one renewal
//! per player at a time), the sessions kept and forgotten, and the entries read and marked.

use super::{Mark, State, StoreEntries, locked};
use crate::TARGET;
use crate::conditions::TcgPlusAccount;
use crate::errors::EntryError;
use bounty_board_core::failures::SourceError;
use bounty_board_core::python::repr::str_of;
use bounty_board_core::python::values::truthy;
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_players::Players;
use bounty_board_settings::ports::{tcg_plus_account, tcg_plus_token};
use bounty_board_stores::StoreEvents;
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Where a player's session stood when a call to TCG+ began. A sign-out meanwhile ends it: what the call brings is
/// then not written back, or the session of a player signed out (or deleted) would be there again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Session {
    pub(super) player_id: i64,
    sign_outs: u64,
}

impl State {
    pub(super) fn session(&self, player_id: i64) -> Session {
        Session {
            player_id,
            sign_outs: self.sign_outs.get(&player_id).copied().unwrap_or_default(),
        }
    }

    /// Whether the player was not signed out since `session`.
    fn still(&self, session: Session) -> bool {
        self.session(session.player_id) == session
    }
}

/// The account kept beside a token (`{"name", "id"}`); a damaged entry still counts as signed in.
pub(crate) fn stored_account(stored: &str) -> TcgPlusAccount {
    let data = if stored.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(stored).unwrap_or_else(|_| {
            tracing::warn!(target: TARGET, "a saved TCG+ account entry is unreadable; showing it without a name");
            Value::Null
        })
    };
    // Python's `str(data.get(name) or "")`: only a damaged entry holds anything but text
    let text = |name: &str| {
        data.get(name)
            .filter(|value| truthy(value))
            .map(str_of)
            .unwrap_or_default()
    };
    TcgPlusAccount::new(text("name"), text("id"))
}

impl<F> StoreEntries<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents,
{
    /// Runs `request` with the player's token, renewing it once if TCG+ turns it down.
    pub(crate) fn call<T>(
        &self,
        player_id: i64,
        request: impl Fn(&str) -> Result<T, SourceError>,
    ) -> Result<T, EntryError> {
        let session = self.session(player_id);
        let token = self.ports.vault.get(&tcg_plus_token(player_id))?;
        if token.is_empty() {
            return Err(EntryError::signed_out(format!(
                "player {player_id} is not signed in to TCG+"
            )));
        }
        match request(&token) {
            Err(SourceError::SignedOut(_)) => {
                tracing::info!(target: TARGET, "TCG+ turned player {player_id}'s session down; renewing it");
            }
            other => return Ok(other?),
        }
        let retried = self
            .renewed(session, &token)
            .and_then(|fresh| Ok(request(&fresh)?));
        if retried.as_ref().is_err_and(EntryError::is_signed_out) {
            self.expire(session)?;
            tracing::warn!(target: TARGET, "player {player_id}'s TCG+ session expired; signed out");
        }
        retried
    }

    /// A new token for one refused; one renewal per player at a time, so a call that was refused while another
    /// was renewing takes the token that one got instead of renewing the old token again.
    fn renewed(&self, session: Session, refused: &str) -> Result<String, EntryError> {
        let player_id = session.player_id;
        let renewing = Arc::clone(self.state().renewing.entry(player_id).or_default());
        let _held = locked(&renewing);
        let current = self.ports.vault.get(&tcg_plus_token(player_id))?;
        if !current.is_empty() && current != refused {
            tracing::debug!(target: TARGET, "player {player_id}'s TCG+ session was already renewed");
            return Ok(current);
        }
        let token = self.ports.api.renew(refused)?;
        self.put_token(session, &token)?;
        Ok(token)
    }

    /// Keeps the token a call brought for `session`; signed out when the player is since.
    pub(super) fn put_token(&self, session: Session, token: &str) -> Result<(), EntryError> {
        let player_id = session.player_id;
        let state = self.state(); // held, so a sign-out comes before, or after and clears it
        if !state.still(session) {
            return Err(EntryError::signed_out(format!(
                "player {player_id} was signed out of TCG+ meanwhile"
            )));
        }
        Ok(self.ports.vault.set(&tcg_plus_token(player_id), token)?)
    }

    pub(crate) fn refresh_player(&self, player_id: i64) {
        let session = self.session(player_id);
        let entered = match self.call(player_id, |token| self.ports.api.entered(token)) {
            Ok(entered) => entered,
            Err(EntryError::Source(SourceError::SignedOut(_))) => return, // already forgotten by `call`
            Err(EntryError::Source(error)) => {
                tracing::warn!(target: TARGET, "reading player {player_id}'s TCG+ entries failed: {error}");
                return;
            }
            Err(error) => {
                // the credential store, for this player only: the others still refresh
                tracing::error!(target: TARGET, "reading player {player_id}'s TCG+ session failed: {error}");
                return;
            }
        };
        let count = entered.len();
        self.learn(session, entered);
        tracing::info!(target: TARGET, "TCG+: player {player_id} entered in {count} upcoming event(s)");
    }

    /// The player's entries as TCG+ told them, unless the player was signed out since.
    pub(super) fn learn(&self, session: Session, entered: BTreeSet<i64>) {
        let state = self.state();
        if state.still(session) {
            self.known_entries().insert(session.player_id, entered);
        }
    }

    /// Marks the event entered or not for the player, unless they were signed out since.
    pub(super) fn mark(&self, session: Session, event_id: i64, mark: Mark) {
        let state = self.state();
        if !state.still(session) {
            return;
        }
        let mut entries = self.known_entries();
        let known = entries.entry(session.player_id).or_default();
        match mark {
            Mark::In => known.insert(event_id),
            Mark::Out => known.remove(&event_id),
        };
    }

    /// Keeps the session a sign-in brought, unless another saved player uses its account or the player was signed out
    /// since it began.
    pub(super) fn keep(
        &self,
        session: Session,
        token: &str,
        account: &TcgPlusAccount,
    ) -> Result<(), EntryError> {
        let player_id = session.player_id;
        self.accounts()?; // loaded, to compare with and to join
        // held until it is all kept: a sign-out comes before, and nothing is kept, or after, and forgets it
        let mut state = self.state();
        if !state.still(session) {
            return Err(EntryError::SignedOutMeanwhile(player_id));
        }
        let accounts = state.accounts.get_or_insert_default();
        let same = |other: &TcgPlusAccount| {
            !account.account_id.is_empty() && other.account_id == account.account_id
        };
        let taken = accounts
            .iter()
            .find(|(id, other)| **id != player_id && same(other));
        if let Some((&other, _)) = taken {
            tracing::warn!(target: TARGET, "TCG+ account for player {player_id} is already player {other}'s; not kept");
            return Err(EntryError::AccountTaken(other));
        }
        self.ports.vault.set(&tcg_plus_token(player_id), token)?;
        let stored = serde_json::json!({"name": account.player_name, "id": account.account_id});
        self.ports
            .vault
            .set(&tcg_plus_account(player_id), &stored.to_string())?;
        accounts.insert(player_id, account.clone());
        self.known_entries().remove(&player_id);
        tracing::info!(target: TARGET, "player {player_id} signed in to TCG+");
        Ok(())
    }

    /// Signs the player out, and ends every [`Session`] of theirs a call under way holds.
    pub(crate) fn forget(&self, player_id: i64) -> Result<(), EntryError> {
        let mut state = self.state();
        self.clear(&mut state, player_id)?;
        *state.sign_outs.entry(player_id).or_default() += 1;
        Ok(())
    }

    /// Drops a session TCG+ no longer takes, unless the player was signed out since, and perhaps in again.
    fn expire(&self, session: Session) -> Result<(), EntryError> {
        let mut state = self.state();
        if state.still(session) {
            self.clear(&mut state, session.player_id)?;
        }
        Ok(())
    }

    fn clear(&self, state: &mut State, player_id: i64) -> Result<(), EntryError> {
        self.ports.vault.set(&tcg_plus_token(player_id), "")?;
        self.ports.vault.set(&tcg_plus_account(player_id), "")?;
        if let Some(accounts) = state.accounts.as_mut() {
            accounts.remove(&player_id);
        }
        self.known_entries().remove(&player_id);
        Ok(())
    }
}
