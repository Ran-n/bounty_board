/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:16.059090
+ Revised: 	2026/12/15 20:24:16.059090
*/

//! Use case: configure notification channels (secrets, Telegram chat) and test them.

use crate::dispatch::{DispatchError, DispatchResult, Dispatcher};
use crate::log::Notifications;
use crate::notify::{ChatFinder, NotifyError};
use crate::text::AlertText;
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use bounty_board_settings::SecretVault;
use bounty_board_settings::ports::{SMTP_PASSWORD, SecretVaultError, TELEGRAM_TOKEN};
use std::sync::Arc;

const TARGET: &str = "bounty_board::notification_setup";

/// The channels' secrets, the Telegram chat lookup and the test alerts.
pub struct NotificationSetup<F> {
    dispatcher: Arc<Dispatcher<F>>,
    vault: Arc<dyn SecretVault>,
    chat_finder: Arc<dyn ChatFinder>,
}

impl<F> NotificationSetup<F>
where
    F: UnitOfWorkFactory,
    F::Work: Notifications,
{
    pub fn new(
        dispatcher: Arc<Dispatcher<F>>,
        vault: Arc<dyn SecretVault>,
        chat_finder: Arc<dyn ChatFinder>,
    ) -> Self {
        Self {
            dispatcher,
            vault,
            chat_finder,
        }
    }

    /// The saved SMTP password; `""` when none.
    pub fn smtp_password(&self) -> Result<String, SecretVaultError> {
        self.vault.get(SMTP_PASSWORD)
    }

    /// The saved Telegram bot token; `""` when none.
    pub fn telegram_token(&self) -> Result<String, SecretVaultError> {
        self.vault.get(TELEGRAM_TOKEN)
    }

    pub fn save_smtp_password(&self, password: &str) -> Result<(), SecretVaultError> {
        self.vault.set(SMTP_PASSWORD, password)
    }

    pub fn save_telegram_token(&self, token: &str) -> Result<(), SecretVaultError> {
        self.vault.set(TELEGRAM_TOKEN, token)
    }

    /// Chat ID of the last message sent to the bot, for the field it's detected into to save; `""` if there is
    /// none. A [`NotifyError`] when Telegram can't be reached or rejects the token.
    pub fn find_telegram_chat(&self) -> Result<String, NotifyError> {
        self.chat_finder.find_chat_id()
    }

    /// A test alert to one player's own email / Telegram only, to check their address works.
    pub fn send_player_test(&self, player_id: i64) -> Result<DispatchResult, DispatchError> {
        tracing::info!(target: TARGET, "sending test notification to player {player_id}");
        self.dispatcher.test_player(player_id)
    }

    pub fn send_test(&self) -> Result<DispatchResult, StoreError> {
        tracing::info!(target: TARGET, "sending test notification");
        self.dispatcher.dispatch(vec![AlertText::shared().test()])
    }
}
