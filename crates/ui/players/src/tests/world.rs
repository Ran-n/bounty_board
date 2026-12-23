/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.341880
+ Revised: 	2026/12/20 17:14:08.383670
*/

//! The made-up world: the app's own use cases, and fakes of everything outside it.

use super::guarded::Guarded;
use crate::{FromModel, Services};
use bounty_board_alerts::{
    ChatFinder, DispatchSetup, Dispatcher, NotificationLog, NotificationSetup, Notifications,
    Notifier, NotifyError, PersonalNotifier, PlayerAlerts,
    testing::{FakeEntries, FakeNotifier},
};
use bounty_board_core::{
    clock::Clock,
    store::{StoreError, UnitOfWork, UnitOfWorkFactory},
    testing::FakeClock,
};
use bounty_board_entries::{
    Arming, AutoEntryRule, AutoEntryRuleStore, AutoEntryRules, AutoEntryStore, EntryPorts,
    EntryRules, RuleParts, StoreEntries,
    testing::{EntriesUow, EntriesWork, FakeSignInWindow, FakeTcgPlusApi, HookedVault},
};
use bounty_board_players::{
    Attendance, AttendanceStore, Player, PlayerStore, Players, SavedPlayers,
};
use bounty_board_settings::{SecretVault, SettingsRepository, testing::FakeSettings};
use bounty_board_stores::{StoreEvent, StoreEventStore, StoreEvents, testing::store_event};
use std::sync::Arc;

/// The entries' transactions, which know who attends too: the saved players want that.
#[derive(Clone, Default)]
pub struct Uow(pub EntriesUow);

pub struct Work(EntriesWork);

impl UnitOfWorkFactory for Uow {
    type Work = Work;

    fn begin(&self) -> Result<Work, StoreError> {
        self.0.begin().map(Work)
    }
}

impl UnitOfWork for Work {
    fn commit(self) -> Result<(), StoreError> {
        self.0.commit()
    }
}

impl Players for Work {
    fn players(&mut self) -> &mut dyn PlayerStore {
        self.0.players()
    }
}

impl Attendance for Work {
    fn attendance(&mut self) -> &mut dyn AttendanceStore {
        &mut self.0.state.players
    }
}

impl StoreEvents for Work {
    fn store_events(&mut self) -> &mut dyn StoreEventStore {
        self.0.store_events()
    }
}

impl Arming for Work {
    fn auto_entries(&mut self) -> &mut dyn AutoEntryStore {
        self.0.auto_entries()
    }
}

impl EntryRules for Work {
    fn auto_entry_rules(&mut self) -> &mut dyn AutoEntryRuleStore {
        self.0.auto_entry_rules()
    }
}

impl Notifications for Work {
    fn notifications(&mut self) -> &mut dyn NotificationLog {
        self.0.notifications()
    }
}

/// The last message to the bot came from chat 5.
struct Chat;

impl ChatFinder for Chat {
    fn find_chat_id(&self) -> Result<String, NotifyError> {
        Ok("5".to_owned())
    }
}

/// What the tab is wired to, and the fakes under it.
pub struct World {
    pub api: Arc<FakeTcgPlusApi>,
    pub window: Arc<FakeSignInWindow>,
    pub vault: Arc<HookedVault>,
    pub settings: Arc<FakeSettings>,
    /// What the tab is given: the use cases, where a test can hold a call or have it fail.
    pub data: Arc<Guarded>,
}

impl World {
    /// Two stores known from a search, Dragon Cards (7) and Hobby Port (30), and no player.
    pub fn new() -> Self {
        let uow = Uow::default();
        let hobby = StoreEvent {
            store_id: 30,
            store_name: "Hobby Port".to_owned(),
            ..store_event(2)
        };
        let now = FakeClock::default().now();
        let listed = uow
            .0
            .update(|state| state.list(&[store_event(1), hobby], now));
        listed.expect("the stores of a search");
        let api = Arc::new(FakeTcgPlusApi::default());
        let window = Arc::new(FakeSignInWindow::default());
        let vault = Arc::new(HookedVault::default());
        let settings = Arc::new(FakeSettings::default());
        let ports = EntryPorts {
            api: api.clone(),
            window: window.clone(),
            vault: vault.clone(),
        };
        let model = model(&uow, ports, settings.clone());
        Self {
            api,
            window,
            vault,
            settings,
            data: Arc::new(Guarded::new(model)),
        }
    }

    pub fn services(&self) -> Services {
        Services {
            data: self.data.clone(),
            settings: self.settings.clone(),
            clock: Arc::new(FakeClock::default()),
        }
    }

    /// A saved player whose `fields` are these; their ID.
    pub fn player(&self, fields: &[(&str, &str)]) -> i64 {
        let added = self.data.model.add_player().expect("a player");
        let id = added.id.expect("an ID");
        for (name, value) in fields {
            let saved = self.data.model.set_field(id, name, value);
            saved.unwrap_or_else(|error| panic!("{name}: {error}"));
        }
        id
    }

    /// Sign the player in with `token` (`token-1` is Ran's and `token-2` Ana's).
    pub fn sign_in(&self, id: i64, token: &str) {
        let signed_in = self.data.model.sign_in_with_token(id, token);
        signed_in.expect("a token TCG+ takes");
    }

    /// The players as stored.
    pub fn players(&self) -> Vec<Player> {
        self.data.model.players().expect("the players")
    }

    /// The player `id` as stored.
    pub fn stored(&self, id: i64) -> Player {
        let mut players = self.players().into_iter();
        players
            .find(|player| player.id == Some(id))
            .expect("a saved player")
    }

    pub fn rules(&self) -> Vec<AutoEntryRule> {
        self.data.model.rules().expect("the rules")
    }
}

/// The app's use cases over the fakes.
fn model(uow: &Uow, ports: EntryPorts, settings: Arc<FakeSettings>) -> Arc<dyn crate::PlayersData> {
    let settings: Arc<dyn SettingsRepository> = settings;
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::default());
    let vault = ports.vault.clone();
    let entries = Arc::new(StoreEntries::new(ports, uow.clone(), clock.clone()));
    let rules = AutoEntryRules::new(
        uow.clone(),
        RuleParts {
            entries: entries.clone(),
            arm: Arc::new(|_, _| Ok(None)),
            changed: Arc::new(|| {}),
            settings: settings.clone(),
            clock: clock.clone(),
        },
    );
    let notifications = notifications(uow, vault, settings);
    Arc::new(FromModel {
        players: Arc::new(SavedPlayers::new(uow.clone(), clock)),
        entries,
        rules: Arc::new(rules),
        notifications,
    })
}

/// Both channels, for the app's alerts and for a player's own.
fn notifications(
    uow: &Uow,
    vault: Arc<dyn SecretVault>,
    settings: Arc<dyn SettingsRepository>,
) -> Arc<NotificationSetup<Uow>> {
    let channels = ["email", "telegram"].map(|channel| Arc::new(FakeNotifier::new(channel)));
    let everyone = channels
        .iter()
        .map(|channel| channel.clone() as Arc<dyn Notifier>);
    let personal = channels
        .iter()
        .map(|channel| channel.clone() as Arc<dyn PersonalNotifier>);
    let players = PlayerAlerts::new(
        uow.clone(),
        personal.collect(),
        Arc::new(FakeEntries::default()),
    );
    let setup = DispatchSetup {
        notifiers: everyone.collect(),
        settings,
        clock: Arc::new(FakeClock::default()),
        fallback_link: "https://example.test".to_owned(),
    };
    let dispatcher = Dispatcher::new(uow.clone(), setup).with_players(Arc::new(players));
    let chat = Arc::new(Chat);
    Arc::new(NotificationSetup::new(Arc::new(dispatcher), vault, chat))
}
