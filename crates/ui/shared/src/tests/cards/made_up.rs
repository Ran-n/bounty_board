/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:32.714828
+ Revised: 	2026/12/20 15:45:22.255986
*/

//! The cards' test world: the real use cases over the model's fakes, with Dragon Cards (event 1) and Hobby Port
//! (event 2) upcoming and the players ran and ana, whom a fake TCG+ knows as `token-1` and `token-2`.

use crate::{
    background::Gate,
    store_event::{FromModel, MAX_READING, Services},
};
use bounty_board_check::StoreEventView;
use bounty_board_core::{
    clock::Clock,
    failures::SourceError,
    stop::StopSignal,
    testing::{FakeClock, start},
};
use bounty_board_entries::{
    AlertSink, Area, AutoEntries, AutoEntryParts, AutoEntryRules, EntryPorts, RuleParts, SinkError,
    StoreEntries,
    testing::{EntriesUow, FakeSignInWindow, FakeTcgPlusApi, HookedVault},
};
use bounty_board_players::{Player, PlayerStore};
use bounty_board_settings::{
    Browsers, SecretVault, SettingsRepository,
    ports::{tcg_plus_account, tcg_plus_token},
    testing::{FakeBrowserCatalog, FakeSettings},
};
use bounty_board_stores::{
    LoggedChange, StoreEvent, StoreEventDetailSource, StoreEventDetails, StoreEventPages,
    testing::{FakeStoreEventDetails, store_event, store_event_details, utc},
};
use jiff::{SignedDuration, Timestamp, civil::date};
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

pub const RAN: i64 = 1;
pub const ANA: i64 = 2;
/// Where the app's window is said to be.
pub const PLACE: Area = Area {
    left: 100,
    top: 50,
    width: 1200,
    height: 900,
};
/// Far longer than a held answer waits in a test.
const LONG: Duration = Duration::from_secs(300);

type Hook = Arc<dyn Fn(i64) + Send + Sync>;

/// The events' TCG+ pages: the model's fake, which can be held or broken on the way.
#[derive(Default)]
pub struct Pages {
    pub known: FakeStoreEventDetails,
    hook: Mutex<Option<Hook>>,
}

impl Pages {
    /// Runs `hook` with the event's ID before each page is given.
    pub fn before(&self, hook: impl Fn(i64) + Send + Sync + 'static) {
        *self.hook.lock().expect("the hook") = Some(Arc::new(hook));
    }

    /// Every page waits for what is returned to be set.
    pub fn hold(&self) -> StopSignal {
        let go = StopSignal::new();
        let held = go.clone();
        self.before(move |_| {
            held.wait(LONG);
        });
        go
    }
}

impl StoreEventDetailSource for Pages {
    fn details(&self, event_id: i64) -> Result<StoreEventDetails, SourceError> {
        let hook = self.hook.lock().expect("the hook").clone();
        if let Some(hook) = hook {
            hook(event_id);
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

/// What the cards are given.
fn services(
    entries: FromModel<EntriesUow>,
    pages: &Arc<Pages>,
    (clock, settings): (&FakeClock, &Arc<FakeSettings>),
) -> Services {
    let installed = Arc::new(FakeBrowserCatalog::default());
    let pages = StoreEventPages::new(Arc::clone(pages) as _, Arc::new(clock.clone()));
    Services {
        entries: Arc::new(entries),
        pages: Arc::new(pages),
        settings: Arc::clone(settings) as _,
        browsers: Arc::new(Browsers::new(installed, Arc::clone(settings) as _)),
        clock: Arc::new(clock.clone()),
        reading: Gate::new(MAX_READING),
    }
}

/// Everything behind the cards.
pub struct World {
    pub api: Arc<FakeTcgPlusApi>,
    pub window: Arc<FakeSignInWindow>,
    pub vault: Arc<HookedVault>,
    pub uow: EntriesUow,
    pub clock: FakeClock,
    pub pages: Arc<Pages>,
    pub settings: Arc<FakeSettings>,
    pub entries: Arc<StoreEntries<EntriesUow>>,
    pub auto: Arc<AutoEntries<EntriesUow>>,
    pub rules: Arc<AutoEntryRules<EntriesUow>>,
    pub services: Services,
    /// The events listed, in the order the tab shows them.
    pub listed: Arc<Mutex<Vec<StoreEventView>>>,
}

impl World {
    /// The world with `signed_in` (of [`RAN`] and [`ANA`]) signed in to TCG+.
    pub fn new(signed_in: &[i64]) -> Self {
        let (api, window, vault): (Arc<FakeTcgPlusApi>, Arc<FakeSignInWindow>, Arc<HookedVault>) =
            Default::default();
        let uow = EntriesUow::default();
        let clock = FakeClock::new(start());
        save_players(&uow);
        signed_in.iter().for_each(|id| sign_in(&vault, *id));
        let ports = EntryPorts {
            api: Arc::clone(&api) as _,
            window: Arc::clone(&window) as _,
            vault: Arc::clone(&vault) as _,
        };
        let entries = StoreEntries::new(ports, uow.clone(), Arc::new(clock.clone()));
        let entries = Arc::new(entries);
        let settings = Arc::new(FakeSettings::default());
        let (auto, rules) = automatic(&entries, &uow, (&clock, &settings));
        let pages = Arc::new(Pages::default());
        let from_model = FromModel {
            entries: Arc::clone(&entries),
            auto_entries: Arc::clone(&auto),
            rules: Arc::clone(&rules),
        };
        let services = services(from_model, &pages, (&clock, &settings));
        let world = Self {
            api,
            window,
            vault,
            uow,
            clock,
            pages,
            settings,
            entries,
            auto,
            rules,
            services,
            listed: Arc::default(),
        };
        world.list(vec![store_event(1), hobby_port()]);
        world
    }

    /// Both players signed in.
    pub fn both() -> Self {
        Self::new(&[RAN, ANA])
    }

    /// These events are what the tab shows from its next reading on.
    pub fn list(&self, events: Vec<StoreEvent>) {
        let now = self.clock.now();
        self.uow
            .update(|state| state.list(&events, now))
            .expect("listed");
        *self.listed.lock().expect("the list") = events.into_iter().map(view).collect();
    }

    /// The events listed, changed by hand.
    pub fn change(&self, change: impl FnOnce(&mut Vec<StoreEventView>)) {
        change(&mut self.listed.lock().expect("the list"));
    }

    /// The events as the board has them.
    pub fn views(&self) -> Vec<StoreEventView> {
        let listed = self.listed.lock();
        listed.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Every TCG+ answer waits for what is returned to be set.
    pub fn hold(&self) -> StopSignal {
        let go = StopSignal::new();
        let held = go.clone();
        let wait = move |_: &str| {
            held.wait(LONG);
        };
        *self.api.check_hook.lock().expect("the hook") = Some(Arc::new(wait));
        go
    }

    /// Every entry sent waits for good; what is read of TCG+ doesn't.
    pub fn hold_registers(&self) {
        let never = StopSignal::new();
        let wait = move |api: &FakeTcgPlusApi, token: &str, event: i64| {
            never.wait(LONG);
            api.answer_register(token, event)
        };
        *self.api.register_hook.lock().expect("the hook") = Some(Arc::new(wait));
    }

    /// Asking TCG+ runs into a bug.
    pub fn break_down(&self) {
        let bug = |_: &str| panic!("division by zero");
        *self.api.check_hook.lock().expect("the hook") = Some(Arc::new(bug));
    }

    /// The TCG+ calls that write: the action, the account's name and the event.
    pub fn calls(&self) -> Vec<(String, String, i64)> {
        self.api.with(|state| state.calls.clone())
    }

    /// Event 1's page as the details tests have it, and no page for event 2.
    pub fn with_pages(self) -> Self {
        self.pages.known.set(1, Ok(dragon_page()));
        self
    }

    /// The details left open, and those open whole.
    pub fn open_details(&self) -> (Vec<i64>, Vec<i64>) {
        let settings = self.settings.current();
        let stores = &settings.view.stores;
        (stores.open_details.clone(), stores.more_details.clone())
    }

    pub fn reads(&self) -> Vec<i64> {
        self.pages.known.read_ids()
    }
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

/// `event` as the board lists it.
pub fn view(event: StoreEvent) -> StoreEventView {
    StoreEventView {
        event,
        distance_km: Some(1.3),
        favourite: false,
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
    }
}

/// Event 2, an hour and a half after event 1 at another store.
pub fn hobby_port() -> StoreEvent {
    let first = store_event(2);
    StoreEvent {
        store_id: 30,
        store_name: "Hobby Port".to_owned(),
        starts_at: first
            .starts_at
            .checked_add(SignedDuration::from_mins(90))
            .expect("in range"),
        ..first
    }
}

/// Event 1's TCG+ page: 12 of 16 in, with everything the second step shows.
pub fn dragon_page() -> StoreEventDetails {
    let change = LoggedChange {
        at: hours_from_start(-72),
        field: "capacity".to_owned(),
        old: "8".to_owned(),
        new: "16".to_owned(),
    };
    StoreEventDetails {
        applicants: 12,
        banner_url: "https://files.test/banner.png".to_owned(),
        changes: vec![change],
        team_size: 2,
        identity_check: true,
        registration_closes_at: Some(utc(date(2026, 10, 9).at(20, 0, 0, 0))),
        ..store_event_details(1)
    }
}

pub fn hours_from_start(hours: i64) -> Timestamp {
    start()
        .checked_add(SignedDuration::from_hours(hours))
        .expect("in range")
}
