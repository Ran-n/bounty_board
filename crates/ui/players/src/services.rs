/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.103257
+ Revised: 	2026/12/20 15:43:35.920308
*/

//! What the Players tab needs of the model: the players, their TCG+ accounts, their automatic entry rules, and the test
//! alert and chat lookup of their own channels.

use bounty_board_alerts::{
    DispatchError, DispatchResult, NotificationSetup, Notifications, NotifyError,
};
use bounty_board_core::{clock::Clock, store::UnitOfWorkFactory};
use bounty_board_entries::{
    Area, Arming, AutoEntryRule, AutoEntryRules, EntryError, EntryRules, StoreEntries,
    TcgPlusAccount,
};
use bounty_board_players::{Attendance, Player, PlayerError, Players, SavedPlayers};
use bounty_board_settings::{SettingsRepository, Switch};
use bounty_board_stores::StoreEvents;
use std::{collections::BTreeMap, sync::Arc};

/// The model as the tab uses it. Everything here waits on something (the database, the vault, TCG+, Telegram), so it is
/// called from background jobs only.
pub trait PlayersData: Send + Sync {
    fn players(&self) -> Result<Vec<Player>, PlayerError>;
    /// A new, empty player to fill in.
    fn add_player(&self) -> Result<Player, PlayerError>;
    fn set_field(&self, player_id: i64, name: &str, value: &str) -> Result<Player, PlayerError>;
    fn set_switch(&self, player_id: i64, name: &str, on: Switch) -> Result<Player, PlayerError>;
    fn delete_player(&self, player_id: i64) -> Result<(), PlayerError>;

    /// Who is signed in to TCG+, by player.
    fn accounts(&self) -> Result<BTreeMap<i64, TcgPlusAccount>, EntryError>;
    /// Waits for the user to sign in, in a window over the app; `None` when it was closed first.
    fn sign_in_with_window(
        &self,
        player_id: i64,
        over: Option<Area>,
    ) -> Result<Option<TcgPlusAccount>, EntryError>;
    fn close_sign_in_window(&self);
    fn sign_in_with_token(&self, player_id: i64, token: &str)
    -> Result<TcgPlusAccount, EntryError>;
    fn sign_out(&self, player_id: i64) -> Result<(), EntryError>;

    /// Every player's automatic entry rules, each player's in their card's order.
    fn rules(&self) -> Result<Vec<AutoEntryRule>, EntryError>;
    /// Every store the app knows, which a rule can name.
    fn stores(&self) -> Result<BTreeMap<i64, String>, EntryError>;
    fn add_rule(&self, player_id: i64) -> Result<AutoEntryRule, EntryError>;
    fn save_rule(&self, rule: &AutoEntryRule) -> Result<AutoEntryRule, EntryError>;
    fn delete_rule(&self, rule_id: i64) -> Result<(), EntryError>;

    /// The chat of the last message sent to the app's bot; empty when there is none.
    fn find_telegram_chat(&self) -> Result<String, NotifyError>;
    /// A test alert to the player's own addresses alone.
    fn send_player_test(&self, player_id: i64) -> Result<DispatchResult, DispatchError>;
}

/// [`PlayersData`] on the use cases.
pub struct FromModel<F> {
    pub players: Arc<SavedPlayers<F>>,
    pub entries: Arc<StoreEntries<F>>,
    pub rules: Arc<AutoEntryRules<F>>,
    pub notifications: Arc<NotificationSetup<F>>,
}

impl<F> PlayersData for FromModel<F>
where
    F: UnitOfWorkFactory + Send + Sync + 'static,
    F::Work: Players + Attendance + StoreEvents + Arming + EntryRules + Notifications,
{
    fn players(&self) -> Result<Vec<Player>, PlayerError> {
        self.players.all()
    }

    fn add_player(&self) -> Result<Player, PlayerError> {
        self.players.add()
    }

    fn set_field(&self, player_id: i64, name: &str, value: &str) -> Result<Player, PlayerError> {
        self.players.set_field(player_id, name, value)
    }

    fn set_switch(&self, player_id: i64, name: &str, on: Switch) -> Result<Player, PlayerError> {
        self.players.set_switch(player_id, name, on)
    }

    fn delete_player(&self, player_id: i64) -> Result<(), PlayerError> {
        self.players.delete(player_id)
    }

    fn accounts(&self) -> Result<BTreeMap<i64, TcgPlusAccount>, EntryError> {
        self.entries.accounts()
    }

    fn sign_in_with_window(
        &self,
        player_id: i64,
        over: Option<Area>,
    ) -> Result<Option<TcgPlusAccount>, EntryError> {
        self.entries.sign_in_with_window(player_id, over)
    }

    fn close_sign_in_window(&self) {
        self.entries.close_sign_in_window();
    }

    fn sign_in_with_token(
        &self,
        player_id: i64,
        token: &str,
    ) -> Result<TcgPlusAccount, EntryError> {
        self.entries.sign_in_with_token(player_id, token)
    }

    fn sign_out(&self, player_id: i64) -> Result<(), EntryError> {
        self.entries.sign_out(player_id)
    }

    fn rules(&self) -> Result<Vec<AutoEntryRule>, EntryError> {
        self.rules.all()
    }

    fn stores(&self) -> Result<BTreeMap<i64, String>, EntryError> {
        self.rules.stores()
    }

    fn add_rule(&self, player_id: i64) -> Result<AutoEntryRule, EntryError> {
        self.rules.add(player_id)
    }

    fn save_rule(&self, rule: &AutoEntryRule) -> Result<AutoEntryRule, EntryError> {
        self.rules.save(rule)
    }

    fn delete_rule(&self, rule_id: i64) -> Result<(), EntryError> {
        self.rules.delete(rule_id)
    }

    fn find_telegram_chat(&self) -> Result<String, NotifyError> {
        self.notifications.find_telegram_chat()
    }

    fn send_player_test(&self, player_id: i64) -> Result<DispatchResult, DispatchError> {
        self.notifications.send_player_test(player_id)
    }
}

/// What the tab is wired to.
#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn PlayersData>,
    /// Has the alert radius, which a rule may look in.
    pub settings: Arc<dyn SettingsRepository>,
    /// Knows today, which a date of birth can't be after.
    pub clock: Arc<dyn Clock>,
}
