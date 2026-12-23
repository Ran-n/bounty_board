/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:21.716319
+ Revised: 	2026/12/15 20:24:21.716319
*/

//! Use case: the players whose details are copied into registration forms, and which tournaments each of them is
//! going to (got a ticket for). Python's `Players`.

use crate::TARGET;
use crate::fields::{ALERT_SWITCHES, EDITABLE_FIELDS};
use crate::player::Player;
use crate::ports::{Attendance, Going, Players};
use crate::validation::field_error;
use bounty_board_core::clock::{Clock, local_date};
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_settings::Switch;
use std::sync::Arc;

/// Why a player could not be changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlayerError {
    /// The typed value can't be saved in that field: why, in words for the user (Python's `InvalidPlayerField`).
    #[error("{0}")]
    Invalid(String),
    /// The name is not one of the editable text fields.
    #[error("{0} is not an editable text player field")]
    NotEditable(String),
    /// The name is not one of the on/off fields.
    #[error("{0} is not an on/off player field")]
    NotSwitch(String),
    /// No player has that ID (deleted meanwhile).
    #[error("no player {0}")]
    Unknown(i64),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// The saved players and their attendance.
pub struct SavedPlayers<F> {
    uow: F,
    clock: Arc<dyn Clock>,
}

impl<F> SavedPlayers<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + Attendance,
{
    pub fn new(uow: F, clock: Arc<dyn Clock>) -> Self {
        Self { uow, clock }
    }

    pub fn all(&self) -> Result<Vec<Player>, PlayerError> {
        let mut work = self.uow.begin()?;
        Ok(work.players().all()?)
    }

    /// A new, empty player to fill in place.
    pub fn add(&self) -> Result<Player, PlayerError> {
        let mut work = self.uow.begin()?;
        let player = work.players().save(&Player::default())?;
        work.commit()?;
        tracing::info!(target: TARGET, "player {} added", player.id.unwrap_or_default());
        Ok(player)
    }

    /// Saves one text field ([`EDITABLE_FIELDS`]). [`PlayerError::Invalid`] (nothing saved) when the value doesn't
    /// fit, [`PlayerError::NotEditable`] for a name that isn't an editable text field.
    pub fn set_field(
        &self,
        player_id: i64,
        name: &str,
        value: &str,
    ) -> Result<Player, PlayerError> {
        if !EDITABLE_FIELDS.contains(&name) {
            tracing::warn!(target: TARGET, "player {player_id}: {name} is not an editable text field");
            return Err(PlayerError::NotEditable(name.to_owned()));
        }
        if let Some(error) = field_error(name, value, local_date(self.clock.now())) {
            return Err(PlayerError::Invalid(error));
        }
        let saved = self.change(player_id, |player| {
            if let Some(field) = player.text_field_mut(name) {
                value.clone_into(field);
            }
        })?;
        // never log the value itself: it's personal data
        tracing::info!(target: TARGET, "player {player_id}: {name} saved");
        Ok(saved)
    }

    /// Saves one on/off field ([`ALERT_SWITCHES`]); [`PlayerError::NotSwitch`] for any other field.
    pub fn set_switch(
        &self,
        player_id: i64,
        name: &str,
        on: Switch,
    ) -> Result<Player, PlayerError> {
        if !ALERT_SWITCHES.contains(&name) {
            tracing::warn!(target: TARGET, "player {player_id}: {name} is not an on/off field");
            return Err(PlayerError::NotSwitch(name.to_owned()));
        }
        let saved = self.change(player_id, |player| {
            if let Some(field) = player.switch_mut(name) {
                *field = on == Switch::On;
            }
        })?;
        let state = if on == Switch::On { "on" } else { "off" };
        tracing::info!(target: TARGET, "player {player_id}: {name} {state}");
        Ok(saved)
    }

    fn change(
        &self,
        player_id: i64,
        edit: impl FnOnce(&mut Player),
    ) -> Result<Player, PlayerError> {
        let mut work = self.uow.begin()?;
        let players = work.players().all()?;
        let mut current = players
            .into_iter()
            .find(|player| player.id == Some(player_id))
            .ok_or(PlayerError::Unknown(player_id))?;
        edit(&mut current);
        let saved = work.players().save(&current.cleaned())?;
        work.commit()?;
        Ok(saved)
    }

    /// Marks (or unmarks) a player as going to a tournament.
    pub fn set_going(
        &self,
        regional_id: i64,
        player_id: i64,
        going: Going,
    ) -> Result<(), PlayerError> {
        let mut work = self.uow.begin()?;
        work.attendance().set(regional_id, player_id, going)?;
        work.commit()?;
        let what = if going == Going::Yes {
            "going to"
        } else {
            "not going to"
        };
        tracing::info!(target: TARGET, "player {player_id} {what} tournament {regional_id}");
        Ok(())
    }

    pub fn delete(&self, player_id: i64) -> Result<(), PlayerError> {
        let mut work = self.uow.begin()?;
        work.players().delete(player_id)?;
        work.commit()?;
        tracing::info!(target: TARGET, "player {player_id} deleted");
        Ok(())
    }
}
