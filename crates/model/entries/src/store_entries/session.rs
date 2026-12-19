/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.516815
+ Revised: 	2026/12/16 03:56:12.870672
*/

//! The players' TCG+ sessions: a call with the player's token, renewed once when TCG+ turns it down (one renewal
//! per player at a time), the sessions kept and forgotten, and the entries read and marked.

use super::{Mark, StoreEntries, locked};
use crate::TARGET;
use crate::conditions::TcgPlusAccount;
use crate::errors::EntryError;
use bounty_board_core::failures::SourceError;
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_players::Players;
use bounty_board_settings::ports::{tcg_plus_account, tcg_plus_token};
use bounty_board_stores::StoreEvents;
use serde_json::Value;
use std::sync::Arc;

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
    let text = |name: &str| match data.get(name) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null | Value::Bool(false)) | None => String::new(),
        Some(Value::Number(n)) if n.as_f64() == Some(0.0) => String::new(),
        Some(Value::Array(items)) if items.is_empty() => String::new(),
        Some(Value::Object(items)) if items.is_empty() => String::new(),
        Some(other) => python_str(other),
    };
    TcgPlusAccount::new(text("name"), text("id"))
}

/// Python's `str()` of a JSON value that is not text (only damaged entries hold one).
fn python_str(value: &Value) -> String {
    match value {
        Value::Bool(true) => "True".to_owned(),
        other => other.to_string(),
    }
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
            .renewed(player_id, &token)
            .and_then(|fresh| Ok(request(&fresh)?));
        if retried.as_ref().is_err_and(EntryError::is_signed_out) {
            self.forget(player_id)?;
            tracing::warn!(target: TARGET, "player {player_id}'s TCG+ session expired; signed out");
        }
        retried
    }

    /// A new token for one refused; one renewal per player at a time, so a call that was refused while another
    /// was renewing takes the token that one got instead of renewing the old token again.
    fn renewed(&self, player_id: i64, refused: &str) -> Result<String, EntryError> {
        let renewing = Arc::clone(self.state().renewing.entry(player_id).or_default());
        let _held = locked(&renewing);
        let current = self.ports.vault.get(&tcg_plus_token(player_id))?;
        if !current.is_empty() && current != refused {
            tracing::debug!(target: TARGET, "player {player_id}'s TCG+ session was already renewed");
            return Ok(current);
        }
        let token = self.ports.api.renew(refused)?;
        self.ports.vault.set(&tcg_plus_token(player_id), &token)?;
        Ok(token)
    }

    pub(crate) fn refresh_player(&self, player_id: i64) {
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
        self.state().entered.insert(player_id, entered);
        tracing::info!(target: TARGET, "TCG+: player {player_id} entered in {count} upcoming event(s)");
    }

    pub(crate) fn mark(&self, player_id: i64, event_id: i64, mark: Mark) {
        let mut state = self.state();
        let known = state.entered.entry(player_id).or_default();
        match mark {
            Mark::In => known.insert(event_id),
            Mark::Out => known.remove(&event_id),
        };
    }

    /// Keeps the session, unless another saved player uses its account.
    pub(crate) fn keep(
        &self,
        player_id: i64,
        token: &str,
        account: &TcgPlusAccount,
    ) -> Result<(), EntryError> {
        if !account.account_id.is_empty() {
            let other = self
                .accounts()?
                .into_iter()
                .find(|(id, other)| *id != player_id && other.account_id == account.account_id);
            if let Some((other, _)) = other {
                tracing::warn!(target: TARGET, "TCG+ account for player {player_id} is already player {other}'s; not kept");
                return Err(EntryError::AccountTaken(other));
            }
        }
        self.ports.vault.set(&tcg_plus_token(player_id), token)?;
        let stored = serde_json::json!({"name": account.player_name, "id": account.account_id});
        self.ports
            .vault
            .set(&tcg_plus_account(player_id), &stored.to_string())?;
        self.accounts()?; // loaded, so the new account joins the others
        let mut state = self.state();
        if let Some(accounts) = state.accounts.as_mut() {
            // in place: a sign-out meanwhile on another thread stays done
            accounts.insert(player_id, account.clone());
        }
        state.entered.remove(&player_id);
        drop(state);
        tracing::info!(target: TARGET, "player {player_id} signed in to TCG+");
        Ok(())
    }

    pub(crate) fn forget(&self, player_id: i64) -> Result<(), EntryError> {
        self.ports.vault.set(&tcg_plus_token(player_id), "")?;
        self.ports.vault.set(&tcg_plus_account(player_id), "")?;
        let mut state = self.state();
        if let Some(accounts) = state.accounts.as_mut() {
            accounts.remove(&player_id);
        }
        state.entered.remove(&player_id);
        Ok(())
    }
}
