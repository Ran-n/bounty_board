/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.207690
+ Revised: 	2026/12/16 03:56:13.574739
*/

//! The store entries wired to fakes of their ports (the Python tests' `wired` fixture): a fake TCG+ that knows
//! `token-1` (Ran, `bnid-1`) and `token-2` (Ana, `bnid-2`), a fake sign-in window that reads `token-1`, a vault,
//! two saved players and a clock that only moves when told.

use crate::StoreEntries;
use crate::store_entries::EntryPorts;
use crate::testing::{EntriesUow, FakeSignInWindow, FakeTcgPlusApi, HookedVault};
use crate::{EntryError, TcgPlusAccount};
use bounty_board_core::testing::{FakeClock, start};
use bounty_board_players::{Player, PlayerStore};
use bounty_board_settings::SecretVault;
use bounty_board_settings::ports::{tcg_plus_account, tcg_plus_token};
use bounty_board_stores::StoreEvent;
use serde_json::json;
use std::sync::Arc;

pub(super) fn ran_account() -> TcgPlusAccount {
    TcgPlusAccount::new("Ran", "bnid-1")
}

pub(super) fn ana_account() -> TcgPlusAccount {
    TcgPlusAccount::new("Ana", "bnid-2")
}

pub(super) struct Wired {
    pub api: Arc<FakeTcgPlusApi>,
    pub window: Arc<FakeSignInWindow>,
    pub vault: Arc<HookedVault>,
    pub uow: EntriesUow,
    pub clock: FakeClock,
    pub entries: Arc<StoreEntries<EntriesUow>>,
    pub ran: i64,
    pub ana: i64,
}

impl Wired {
    pub(super) fn new() -> Self {
        let uow = EntriesUow::default();
        let (ran, ana) = uow.update(|state| {
            let mut add = || {
                state
                    .players
                    .save(&Player::default())
                    .expect("a player")
                    .id
                    .expect("an id")
            };
            (add(), add())
        });
        let (api, window, vault) = (Arc::default(), Arc::default(), Arc::default());
        let clock = FakeClock::new(start());
        let mut wired = Self {
            api,
            window,
            vault,
            uow,
            clock,
            entries: Arc::new(Self::placeholder()),
            ran,
            ana,
        };
        wired.entries = Arc::new(wired.fresh());
        wired
    }

    /// Ran signed in as `token-1`; Ana not signed in.
    pub(super) fn signed_in() -> Self {
        let wired = Self::new();
        wired.keep(wired.ran, "token-1", &ran_account());
        wired
    }

    fn placeholder() -> StoreEntries<EntriesUow> {
        let ports = EntryPorts {
            api: Arc::new(FakeTcgPlusApi::default()),
            window: Arc::new(FakeSignInWindow::default()),
            vault: Arc::new(HookedVault::default()),
        };
        StoreEntries::new(
            ports,
            EntriesUow::default(),
            Arc::new(FakeClock::new(start())),
        )
    }

    /// Another store entries on the same ports and storage (the app after a restart).
    pub(super) fn fresh(&self) -> StoreEntries<EntriesUow> {
        let ports = EntryPorts {
            api: Arc::clone(&self.api) as _,
            window: Arc::clone(&self.window) as _,
            vault: Arc::clone(&self.vault) as _,
        };
        StoreEntries::new(ports, self.uow.clone(), Arc::new(self.clock.clone()))
    }

    /// Keeps a player's session as a sign-in does.
    pub(super) fn keep(&self, player_id: i64, token: &str, account: &TcgPlusAccount) {
        let kept = json!({"name": account.player_name, "id": account.account_id}).to_string();
        self.vault
            .set(&tcg_plus_token(player_id), token)
            .expect("kept");
        self.vault
            .set(&tcg_plus_account(player_id), &kept)
            .expect("kept");
    }

    pub(super) fn token_of(&self, player_id: i64) -> String {
        self.vault
            .get(&tcg_plus_token(player_id))
            .expect("readable")
    }

    /// These store events, as the app has them after a search.
    pub(super) fn list(&self, events: &[StoreEvent]) {
        let now = self.clock_now();
        self.uow
            .update(|state| state.list(events, now))
            .expect("listed");
    }

    pub(super) fn clock_now(&self) -> jiff::Timestamp {
        bounty_board_core::clock::Clock::now(&self.clock)
    }

    /// The TCG+ calls that write (`register`, `cancel`), with the account name and event.
    pub(super) fn calls(&self) -> Vec<(String, String, i64)> {
        self.api.with(|s| s.calls.clone())
    }
}

/// Whether the error is the player being signed out.
pub(super) fn signed_out<T: std::fmt::Debug>(found: Result<T, EntryError>) -> bool {
    matches!(found, Err(ref error) if error.is_signed_out())
}

pub(super) fn call(action: &str, name: &str, event_id: i64) -> (String, String, i64) {
    (action.to_owned(), name.to_owned(), event_id)
}
