/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.343266
+ Revised: 	2026/12/20 17:14:07.955061
*/

//! Why a store entry call failed: TCG+ (signed out included), the credential store, the database, the TCG+ window,
//! an account another player already uses (Python's `AccountTakenError`), a sign-out that overtook a sign-in, or a call that panicked (a bug).

use crate::ports::SignInWindowError;
use bounty_board_core::failures::{SecretVaultError, SourceError};
use bounty_board_core::store::StoreError;
use std::error::Error;

/// A failed store entry call.
#[derive(Debug, Clone, thiserror::Error)]
pub enum EntryError {
    #[error(transparent)]
    Source(#[from] SourceError),
    #[error(transparent)]
    Vault(#[from] SecretVaultError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Window(#[from] SignInWindowError),
    /// The TCG+ account is already signed in for another saved player (that player's ID).
    #[error("TCG+ account already used by player {0}")]
    AccountTaken(i64),
    /// The player was signed out, or deleted, while their sign-in was still being checked: nothing of it is kept.
    #[error("player {0} was signed out meanwhile; the sign-in is not kept")]
    SignedOutMeanwhile(i64),
    /// The call panicked (a bug; its message): caught where one player's bug must not stop the others.
    #[error("panicked: {0}")]
    Panicked(String),
}

impl EntryError {
    /// The player is signed out: TCG+ no longer accepts their session, or they have none.
    pub fn signed_out(message: impl Into<String>) -> Self {
        Self::Source(SourceError::SignedOut(message.into()))
    }

    pub fn is_signed_out(&self) -> bool {
        matches!(self, Self::Source(SourceError::SignedOut(_)))
    }

    /// A failure TCG+ or the credential store gave in words of their own (signed out, unreachable, refused, a
    /// locked vault); anything else is a bug.
    pub fn is_expected(&self) -> bool {
        matches!(self, Self::Source(_) | Self::Vault(_))
    }

    /// The failure when it is [expected](Self::is_expected); `Err` with it when it is a bug, for the caller to
    /// pass on with `?`.
    pub fn expected(self) -> Result<Self, Self> {
        if self.is_expected() {
            Ok(self)
        } else {
            Err(self)
        }
    }

    /// The failure itself, for `failure_text`.
    pub fn cause(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Source(error) => error,
            Self::Vault(error) => error,
            Self::Store(error) => error,
            Self::Window(error) => error,
            Self::AccountTaken(_) | Self::SignedOutMeanwhile(_) | Self::Panicked(_) => self,
        }
    }
}
