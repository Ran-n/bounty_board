/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.902630
+ Revised: 	2026/12/20 17:14:08.420811
*/

//! The use cases as the tab is given them in a test: every call is written down, checked to be off the UI thread, and
//! can be held or made to fail.

use crate::PlayersData;
use bounty_board_alerts::{DispatchError, DispatchResult, NotifyError};
use bounty_board_core::{failures::SourceError, store::StoreError};
use bounty_board_entries::{Area, AutoEntryRule, EntryError, TcgPlusAccount};
use bounty_board_players::{Player, PlayerError};
use bounty_board_settings::{SecretVaultError, Switch};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::{self, ThreadId},
    time::{Duration, Instant},
};

/// How a call is made to fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The credential store is locked.
    Vault,
    /// TCG+ or Telegram can't be reached.
    Offline,
    /// The database fails.
    Database,
    /// A bug: it panics.
    Bug,
}

/// What one of the calls meets.
#[derive(Clone, Copy, Debug, Default)]
struct Plan {
    trouble: Option<Trouble>,
    held: bool,
}

pub struct Guarded {
    /// The use cases themselves, for the test's own use.
    pub model: Arc<dyn PlayersData>,
    ui: ThreadId,
    plans: Mutex<BTreeMap<&'static str, Plan>>,
    calls: Mutex<Vec<&'static str>>,
    /// The sign-ins that were answered.
    ended: Mutex<Vec<&'static str>>,
    /// A test in another process holds the call `<name>` while `hold-<name>` is in this folder, and has it fail as the
    /// credential store would while `fail-<name>` is.
    pub folder: Option<PathBuf>,
}

impl Guarded {
    /// Made on the UI thread, where none of the calls may come.
    pub fn new(model: Arc<dyn PlayersData>) -> Self {
        Self {
            model,
            ui: thread::current().id(),
            plans: Mutex::default(),
            calls: Mutex::default(),
            ended: Mutex::default(),
            folder: None,
        }
    }

    /// Every call of `name` fails from now on; `None`: they work again.
    pub fn fail(&self, name: &'static str, trouble: Option<Trouble>) {
        locked(&self.plans).entry(name).or_default().trouble = trouble;
    }

    /// Every call of `name` waits until it is [let go](Self::let_go).
    pub fn hold(&self, name: &'static str) {
        locked(&self.plans).entry(name).or_default().held = true;
    }

    pub fn let_go(&self, name: &'static str) {
        locked(&self.plans).entry(name).or_default().held = false;
    }

    /// How often `name` was called.
    pub fn called(&self, name: &str) -> usize {
        let calls = locked(&self.calls);
        calls.iter().filter(|call| **call == name).count()
    }

    /// How often the sign-in called `name` was answered.
    pub fn ended(&self, name: &str) -> usize {
        let ended = locked(&self.ended);
        ended.iter().filter(|call| **call == name).count()
    }

    fn plan(&self, name: &str) -> Plan {
        let mut plan = locked(&self.plans).get(name).copied().unwrap_or_default();
        if let Some(folder) = &self.folder {
            plan.held |= folder.join(format!("hold-{name}")).exists();
            if folder.join(format!("fail-{name}")).exists() {
                plan.trouble = Some(Trouble::Vault);
            }
        }
        plan
    }

    /// The call `name` came: what it is to do.
    fn met<E>(&self, name: &'static str, error: impl Fn(Trouble) -> E) -> Result<(), E> {
        assert_ne!(thread::current().id(), self.ui, "{name} on the UI thread");
        locked(&self.calls).push(name);
        let deadline = Instant::now() + Duration::from_secs(60);
        while self.plan(name).held {
            assert!(Instant::now() < deadline, "{name} was never let go");
            thread::sleep(Duration::from_millis(2));
        }
        match self.plan(name).trouble {
            Some(Trouble::Bug) => panic!("{name} has a bug"),
            Some(trouble) => Err(error(trouble)),
            None => Ok(()),
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn database() -> StoreError {
    StoreError::Failed("database is locked".to_owned())
}

fn entry_error(trouble: Trouble) -> EntryError {
    match trouble {
        Trouble::Vault => SecretVaultError("locked".to_owned()).into(),
        Trouble::Offline => SourceError::Unreachable("TCG+ down".to_owned()).into(),
        Trouble::Database | Trouble::Bug => database().into(),
    }
}

fn player_error(_: Trouble) -> PlayerError {
    database().into()
}

impl PlayersData for Guarded {
    fn players(&self) -> Result<Vec<Player>, PlayerError> {
        self.met("players", player_error)?;
        self.model.players()
    }

    fn add_player(&self) -> Result<Player, PlayerError> {
        self.met("add_player", player_error)?;
        self.model.add_player()
    }

    fn set_field(&self, player_id: i64, name: &str, value: &str) -> Result<Player, PlayerError> {
        self.met("set_field", player_error)?;
        self.model.set_field(player_id, name, value)
    }

    fn set_switch(&self, player_id: i64, name: &str, on: Switch) -> Result<Player, PlayerError> {
        self.met("set_switch", player_error)?;
        self.model.set_switch(player_id, name, on)
    }

    fn delete_player(&self, player_id: i64) -> Result<(), PlayerError> {
        self.met("delete_player", player_error)?;
        self.model.delete_player(player_id)
    }

    fn accounts(&self) -> Result<BTreeMap<i64, TcgPlusAccount>, EntryError> {
        self.met("accounts", entry_error)?;
        self.model.accounts()
    }

    fn sign_in_with_window(
        &self,
        player_id: i64,
        over: Option<Area>,
    ) -> Result<Option<TcgPlusAccount>, EntryError> {
        self.met("sign_in_with_window", entry_error)?;
        let answer = self.model.sign_in_with_window(player_id, over);
        locked(&self.ended).push("sign_in_with_window");
        answer
    }

    fn close_sign_in_window(&self) {
        let met = self.met("close_sign_in_window", entry_error);
        met.expect("closing a window can't fail");
        self.model.close_sign_in_window();
    }

    fn sign_in_with_token(
        &self,
        player_id: i64,
        token: &str,
    ) -> Result<TcgPlusAccount, EntryError> {
        self.met("sign_in_with_token", entry_error)?;
        let answer = self.model.sign_in_with_token(player_id, token);
        locked(&self.ended).push("sign_in_with_token");
        answer
    }

    fn sign_out(&self, player_id: i64) -> Result<(), EntryError> {
        self.met("sign_out", entry_error)?;
        self.model.sign_out(player_id)
    }

    fn rules(&self) -> Result<Vec<AutoEntryRule>, EntryError> {
        self.met("rules", entry_error)?;
        self.model.rules()
    }

    fn stores(&self) -> Result<BTreeMap<i64, String>, EntryError> {
        self.met("stores", entry_error)?;
        self.model.stores()
    }

    fn add_rule(&self, player_id: i64) -> Result<AutoEntryRule, EntryError> {
        self.met("add_rule", entry_error)?;
        self.model.add_rule(player_id)
    }

    fn save_rule(&self, rule: &AutoEntryRule) -> Result<AutoEntryRule, EntryError> {
        self.met("save_rule", entry_error)?;
        self.model.save_rule(rule)
    }

    fn delete_rule(&self, rule_id: i64) -> Result<(), EntryError> {
        self.met("delete_rule", entry_error)?;
        self.model.delete_rule(rule_id)
    }

    fn find_telegram_chat(&self) -> Result<String, NotifyError> {
        let error = |_| NotifyError("timed out".to_owned());
        self.met("find_telegram_chat", error)?;
        self.model.find_telegram_chat()
    }

    fn send_player_test(&self, player_id: i64) -> Result<DispatchResult, DispatchError> {
        let error = |_| DispatchError::from(database());
        self.met("send_player_test", error)?;
        self.model.send_player_test(player_id)
    }
}
