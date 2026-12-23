/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:13.207850
+ Revised: 	2026/12/20 15:29:13.207850
*/

//! Who is signed in to TCG+, for the entry rows (`read_entry_players` of the Python `ui/views/store_entry.py`).

use crate::TARGET;
use crate::errors::EntryError;
use crate::store_entries::StoreEntries;
use bounty_board_core::failures::SecretVaultError;
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_players::{Player, Players};
use bounty_board_stores::StoreEvents;

/// The saved players signed in to TCG+, in the Players tab's order, and the credential store's error when the sessions
/// could not be read (then nobody is shown as signed in).
#[derive(Debug, Clone, Default)]
pub struct EntryPlayers {
    pub players: Vec<Player>,
    pub vault_error: Option<SecretVaultError>,
}

impl<F> StoreEntries<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents,
{
    /// Reads who is signed in: the credential store and the database, so never on the window's thread.
    pub fn signed_in_players(&self) -> Result<EntryPlayers, EntryError> {
        let accounts = match self.accounts() {
            Ok(accounts) => accounts,
            Err(EntryError::Vault(error)) => {
                tracing::error!(target: TARGET, "TCG+ sessions unreadable: {error}");
                return Ok(EntryPlayers {
                    players: Vec::new(),
                    vault_error: Some(error),
                });
            }
            Err(error) => return Err(error),
        };
        let mut players = self.uow.begin()?.players().all()?;
        players.retain(|player| player.id.is_some_and(|id| accounts.contains_key(&id)));
        Ok(EntryPlayers {
            players,
            vault_error: None,
        })
    }
}
