/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:31.673900
+ Revised: 	2026/12/23 15:00:30.389317
*/

//! What the shared cards are given: the real entry use cases over the model's fakes, and the events' TCG+ pages.

use bounty_board_core::{
    clock::Clock, failures::SourceError, stop::StopSignal, testing::FakeClock,
};
use bounty_board_entries::{
    AlertSink, AutoEntries, AutoEntryParts, AutoEntryRules, EntryPorts, RuleParts, SinkError,
    StoreEntries,
    testing::{EntriesUow, FakeSignInWindow, FakeTcgPlusApi, HookedVault},
};
use bounty_board_players::{Player, PlayerStore};
use bounty_board_settings::{
    Browsers, SecretVault,
    ports::{tcg_plus_account, tcg_plus_token},
    testing::{FakeBrowserCatalog, FakeSettings},
};
use bounty_board_stores::{
    StoreEvent, StoreEventDetailSource, StoreEventDetails, StoreEventPages,
    testing::FakeStoreEventDetails,
};
use bounty_board_ui_shared::{
    background::Gate,
    store_event::{FromModel, MAX_READING, Services},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
    time::Duration,
};

pub const RAN: i64 = 1;
pub const ANA: i64 = 2;
/// Far longer than a held page waits in a test.
const LONG: Duration = Duration::from_secs(300);

/// The events' TCG+ pages: the model's fake, each of which can be held on the way.
#[derive(Default)]
pub struct Pages {
    pub known: FakeStoreEventDetails,
    held: Mutex<BTreeMap<i64, StopSignal>>,
}

impl Pages {
    /// The page of `event_id` waits for what is returned to be set.
    pub fn hold(&self, event_id: i64) -> StopSignal {
        let go = StopSignal::new();
        let mut held = self.held.lock().expect("the hold");
        held.insert(event_id, go.clone());
        go
    }
}

impl StoreEventDetailSource for Pages {
    fn details(&self, event_id: i64) -> Result<StoreEventDetails, SourceError> {
        let held = self.held.lock().expect("the hold").get(&event_id).cloned();
        if let Some(go) = held {
            go.wait(LONG);
        }
        self.known.details(event_id)
    }
}

/// Alerts nobody reads: the timer, which sends them, never runs here.
struct Unread;

impl AlertSink for Unread {
    fn dispatch(&self, _: Vec<bounty_board_alerts::Alert>) -> Result<(), SinkError> {
        Ok(())
    }
}

pub struct Cards {
    pub api: Arc<FakeTcgPlusApi>,
    pub vault: Arc<HookedVault>,
    pub uow: EntriesUow,
    pub entries: Arc<StoreEntries<EntriesUow>>,
    pub pages: Arc<Pages>,
    pub services: Services,
}

impl Cards {
    /// The players ran and ana, `signed_in` of them signed in to TCG+.
    pub fn new(signed_in: &[i64], settings: &Arc<FakeSettings>, clock: &FakeClock) -> Self {
        let (api, window, vault): (Arc<FakeTcgPlusApi>, Arc<FakeSignInWindow>, Arc<HookedVault>) =
            Default::default();
        let uow = EntriesUow::default();
        save_players(&uow);
        signed_in.iter().for_each(|id| sign_in(&vault, *id));
        let ports = EntryPorts {
            api: Arc::clone(&api) as _,
            window: window as _,
            vault: Arc::clone(&vault) as _,
        };
        let entries = Arc::new(StoreEntries::new(
            ports,
            uow.clone(),
            Arc::new(clock.clone()),
        ));
        let (auto, rules) = automatic(&entries, &uow, (clock, settings));
        let pages = Arc::new(Pages::default());
        let from_model = FromModel {
            entries: Arc::clone(&entries),
            auto_entries: auto,
            rules,
        };
        let installed = Arc::new(FakeBrowserCatalog::default());
        let read = StoreEventPages::new(Arc::clone(&pages) as _, Arc::new(clock.clone()));
        let services = Services {
            entries: Arc::new(from_model),
            pages: Arc::new(read),
            settings: Arc::clone(settings) as _,
            browsers: Arc::new(Browsers::new(installed, Arc::clone(settings) as _)),
            clock: Arc::new(clock.clone()),
            reading: Gate::new(MAX_READING),
        };
        Self {
            api,
            vault,
            uow,
            entries,
            pages,
            services,
        }
    }

    /// These events can be entered from now on.
    pub fn list(&self, events: Vec<StoreEvent>, clock: &FakeClock) {
        let now = clock.now();
        self.uow
            .update(|state| state.list(&events, now))
            .expect("listed");
    }

    /// TCG+ says `player` is entered in these events.
    pub fn enter(&self, player: i64, events: &[i64]) {
        self.api.with(|state| {
            let entered = (
                format!("bnid-{player}"),
                events.iter().copied().collect::<BTreeSet<_>>(),
            );
            state.entries.extend([entered]);
        });
        self.entries.refresh(None);
    }
}

/// The two players the cards can enter, saved in the order of their IDs.
fn save_players(uow: &EntriesUow) {
    uow.update(|state| {
        for name in ["ran", "ana"] {
            let player = Player {
                username: name.to_owned(),
                ..Player::default()
            };
            state.players.save(&player).expect("a player");
        }
    });
}

fn automatic(
    entries: &Arc<StoreEntries<EntriesUow>>,
    uow: &EntriesUow,
    (clock, settings): (&FakeClock, &Arc<FakeSettings>),
) -> (
    Arc<AutoEntries<EntriesUow>>,
    Arc<AutoEntryRules<EntriesUow>>,
) {
    let parts = AutoEntryParts {
        entries: Arc::clone(entries),
        alerts: Arc::new(Unread),
        clock: Arc::new(clock.clone()),
    };
    let auto = Arc::new(AutoEntries::new(uow.clone(), parts).expect("the arms read"));
    let arming = Arc::clone(&auto);
    let parts = RuleParts {
        entries: Arc::clone(entries),
        arm: Arc::new(move |player, event| arming.arm(player, event)),
        changed: Arc::new(|| {}),
        settings: Arc::clone(settings) as _,
        clock: Arc::new(clock.clone()),
    };
    (auto, Arc::new(AutoEntryRules::new(uow.clone(), parts)))
}

/// Keeps the player's session as a sign-in does.
fn sign_in(vault: &HookedVault, player_id: i64) {
    let name = if player_id == RAN { "Ran" } else { "Ana" };
    let account = serde_json::json!({"name": name, "id": format!("bnid-{player_id}")});
    let token = format!("token-{player_id}");
    vault.set(&tcg_plus_token(player_id), &token).expect("kept");
    vault
        .set(&tcg_plus_account(player_id), &account.to_string())
        .expect("kept");
}
