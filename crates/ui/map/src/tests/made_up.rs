/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.688733
+ Revised: 	2026/12/21 06:15:43.490794
*/

//! The Map tab's test world: a made-up model of the tournaments, store events and players (`FakeMap`), made-up tiles
//! (`made_up_tiles`, never Esri's), and the real store event entries over the model's fakes, with the players ran and
//! ana signed in to TCG+. The clock stands at 2026-10-04 10:00 UTC.

use crate::{MapData, Services};
use bounty_board_check::{RegionalView, StoreEventView};
use bounty_board_core::{
    events::TOURNAMENT_TYPES,
    geo::Coordinates,
    pictures::ImageSource,
    store::StoreError,
    testing::{FakeClock, start},
};
use bounty_board_entries::{
    AlertSink, AutoEntries, AutoEntryParts, AutoEntryRules, EntryPorts, RuleParts, SinkError,
    StoreEntries,
    testing::{EntriesUow, FakeSignInWindow, FakeTcgPlusApi, HookedVault},
};
use bounty_board_i18n::{decimal, t_with};
use bounty_board_players::{Going, Player, PlayerError, PlayerStore};
use bounty_board_settings::{
    Browsers, KNOWN_REGIONS, LoadProblem, SecretVault, SettingsLocked, SettingsRepository,
    ports::{tcg_plus_account, tcg_plus_token},
    testing::{FakeBrowserCatalog, FakeSettings},
};
use bounty_board_stores::{StoreEvent, StoreEventPages, testing::FakeStoreEventDetails};
use bounty_board_ui_shared::{
    background::Gate,
    store_event::{self, MAX_READING},
    tournament::{GoingData, ImageOf, PanelServices},
};
use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

pub const RAN: i64 = 1;
pub const ANA: i64 = 2;

/// What is stored, and what was asked of it.
#[derive(Default)]
pub struct Model {
    pub views: Vec<RegionalView>,
    pub store_views: Vec<StoreEventView>,
    pub players: Vec<Player>,
    /// How often the tournaments, and the store events, were read.
    pub reads: usize,
    pub store_reads: usize,
    /// How often the store events were searched again.
    pub searches: usize,
    /// Every "going" written: tournament, player, choice.
    pub going: Vec<(i64, i64, Going)>,
}

/// What the tab reads and asks for; a read on the thread the window runs on fails the test.
pub struct FakeMap {
    model: Mutex<Model>,
    settings: Arc<FakeSettings>,
    window: thread::ThreadId,
}

impl FakeMap {
    pub fn with<T>(&self, change: impl FnOnce(&mut Model) -> T) -> T {
        change(&mut self.model())
    }

    fn model(&self) -> MutexGuard<'_, Model> {
        self.model.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same, for what reads the database.
    fn away(&self) -> MutexGuard<'_, Model> {
        assert_ne!(thread::current().id(), self.window, "read on the UI thread");
        self.model()
    }
}

/// `names` with the known ones first, in their order, then the others alphabetically, as the board orders them.
fn known_first<'a>(names: impl Iterator<Item = &'a str>, known: &[&str]) -> Vec<String> {
    let mut seen: Vec<&str> = names.filter(|name| !name.is_empty()).collect();
    seen.sort_unstable();
    seen.dedup();
    let first = known.iter().filter(|name| seen.contains(name)).copied();
    let rest = seen.iter().filter(|name| !known.contains(name)).copied();
    first.chain(rest).map(str::to_owned).collect()
}

impl MapData for FakeMap {
    fn regionals(&self) -> Result<Vec<RegionalView>, StoreError> {
        let mut model = self.away();
        model.reads += 1;
        Ok(model.views.clone())
    }

    fn store_events(&self) -> Result<Vec<StoreEventView>, StoreError> {
        let favourites = self.settings.current().stores.favourite_stores.clone();
        let mut model = self.away();
        model.store_reads += 1;
        let mut views = model.store_views.clone();
        for view in &mut views {
            view.favourite = favourites.contains(&view.event.store_id);
        }
        Ok(views)
    }

    fn players(&self) -> Result<Vec<Player>, PlayerError> {
        Ok(self.away().players.clone())
    }

    fn regions(&self, views: &[RegionalView]) -> Vec<String> {
        known_first(
            views.iter().map(|view| view.regional.region.as_str()),
            &KNOWN_REGIONS,
        )
    }

    fn tournament_types(&self, views: &[RegionalView]) -> Vec<String> {
        known_first(
            views.iter().map(|view| view.tournament.as_str()),
            &TOURNAMENT_TYPES,
        )
    }

    fn set_home_at(&self, place: Coordinates) -> Result<(), SettingsLocked> {
        let (lat, lon) = (decimal(place.latitude, 4), decimal(place.longitude, 4));
        let label = t_with("home.map_point", &[("lat", &lat), ("lon", &lon)]);
        self.settings.update(&mut |settings| {
            settings.home.label.clone_from(&label);
            settings.home.latitude = Some(place.latitude);
            settings.home.longitude = Some(place.longitude);
        })?;
        tracing::info!(target: "bounty_board::stores", "home location picked on the map");
        Ok(())
    }

    fn search_stores(&self) {
        self.model().searches += 1;
    }

    fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked> {
        let settings = self.settings.update(&mut |settings| {
            let chosen = &mut settings.stores.favourite_stores;
            if chosen.contains(&store_id) {
                chosen.retain(|id| *id != store_id);
            } else {
                chosen.push(store_id);
            }
        })?;
        Ok(settings.stores.favourite_stores.contains(&store_id))
    }
}

impl GoingData for FakeMap {
    fn set_going(&self, regional_id: i64, player_id: i64, going: Going) -> Result<(), PlayerError> {
        let mut model = self.away();
        model.going.push((regional_id, player_id, going));
        let view = model.views.iter_mut().find(|view| view.id == regional_id);
        if let Some(view) = view {
            match going {
                Going::Yes => view.going.insert(player_id),
                Going::No => view.going.remove(&player_id),
            };
        }
        Ok(())
    }
}

/// Alerts nobody reads: the timer, which sends them, never runs here.
struct Unread;

impl AlertSink for Unread {
    fn dispatch(&self, _: Vec<bounty_board_alerts::Alert>) -> Result<(), SinkError> {
        Ok(())
    }
}

/// Everything behind the tab.
pub struct World {
    pub data: Arc<FakeMap>,
    pub tiles: Arc<super::made_up_tiles::MadeUpTiles>,
    pub settings: Arc<FakeSettings>,
    pub clock: FakeClock,
    pub catalog: Arc<FakeBrowserCatalog>,
    #[cfg_attr(
        not(windows),
        expect(dead_code, reason = "read by the pages of the real-window tests only")
    )]
    pub api: Arc<FakeTcgPlusApi>,
    pub uow: EntriesUow,
    pub pages: Arc<FakeStoreEventDetails>,
    /// What a prize picture's address is drawn from: the address itself, unless the test says otherwise.
    pub image: ImageOf,
    entries: Arc<dyn store_event::EntryData>,
}

impl World {
    /// A world of `views` and `store_views`, the window being run on this thread.
    pub fn new(views: Vec<RegionalView>, store_views: Vec<StoreEventView>) -> Self {
        let settings = Arc::new(FakeSettings::default());
        let clock = FakeClock::new(start());
        let model = Model {
            views,
            store_views,
            ..Model::default()
        };
        let data = Arc::new(FakeMap {
            model: Mutex::new(model),
            settings: Arc::clone(&settings),
            window: thread::current().id(),
        });
        let (api, uow) = (Arc::new(FakeTcgPlusApi::default()), EntriesUow::default());
        let entries = entries(&api, &uow, (&clock, &settings));
        let world = Self {
            data,
            tiles: Arc::default(),
            catalog: Arc::default(),
            api,
            uow,
            pages: Arc::default(),
            image: Arc::new(|url: &str| ImageSource::Url(url.to_owned())),
            entries,
            settings,
            clock,
        };
        world.list_stores();
        world
    }

    /// The store events are what TCG+ lists, for the entries.
    pub fn list_stores(&self) {
        let events: Vec<StoreEvent> = self.data.with(|model| {
            model
                .store_views
                .iter()
                .map(|view| view.event.clone())
                .collect()
        });
        let now = start();
        self.uow
            .update(|state| state.list(&events, now))
            .expect("listed");
    }

    /// Settings can no longer be written: they were locked at start-up.
    pub fn lock_settings(&self) {
        *self.settings.problem.lock().expect("the problem") = Some(LoadProblem::Locked);
    }

    pub fn services(&self) -> Services {
        let browsers = Arc::new(Browsers::new(
            Arc::clone(&self.catalog) as _,
            Arc::clone(&self.settings) as _,
        ));
        let clock = Arc::new(self.clock.clone());
        let pages = StoreEventPages::new(Arc::clone(&self.pages) as _, clock.clone());
        let store_events = store_event::Services {
            entries: Arc::clone(&self.entries),
            pages: Arc::new(pages),
            settings: Arc::clone(&self.settings) as _,
            browsers: Arc::clone(&browsers),
            clock: clock.clone(),
            reading: Gate::new(MAX_READING),
        };
        Services {
            data: Arc::clone(&self.data) as _,
            settings: Arc::clone(&self.settings) as _,
            browsers: Arc::clone(&browsers),
            clock,
            tiles: Arc::clone(&self.tiles) as _,
            panels: PanelServices {
                going: Arc::clone(&self.data) as _,
                image: Arc::clone(&self.image),
                browsers,
            },
            store_events,
        }
    }
}

/// The real entries over the model's fakes, ran and ana saved and signed in.
fn entries(
    api: &Arc<FakeTcgPlusApi>,
    uow: &EntriesUow,
    (clock, settings): (&FakeClock, &Arc<FakeSettings>),
) -> Arc<dyn store_event::EntryData> {
    let (window, vault) = signed_in(uow);
    let ports = EntryPorts {
        api: Arc::clone(api) as _,
        window: window as _,
        vault: vault as _,
    };
    let entries = Arc::new(StoreEntries::new(
        ports,
        uow.clone(),
        Arc::new(clock.clone()),
    ));
    let parts = AutoEntryParts {
        entries: Arc::clone(&entries),
        alerts: Arc::new(Unread),
        clock: Arc::new(clock.clone()),
    };
    let auto = Arc::new(AutoEntries::new(uow.clone(), parts).expect("the arms read"));
    let arming = Arc::clone(&auto);
    let parts = RuleParts {
        entries: Arc::clone(&entries),
        arm: Arc::new(move |player, event| arming.arm(player, event)),
        changed: Arc::new(|| {}),
        settings: Arc::clone(settings) as _,
        clock: Arc::new(clock.clone()),
    };
    let rules = Arc::new(AutoEntryRules::new(uow.clone(), parts));
    Arc::new(store_event::FromModel {
        entries,
        auto_entries: auto,
        rules,
    })
}

/// Ran and ana saved, and signed in to TCG+ in the vault.
fn signed_in(uow: &EntriesUow) -> (Arc<FakeSignInWindow>, Arc<HookedVault>) {
    let (window, vault): (Arc<FakeSignInWindow>, Arc<HookedVault>) = Default::default();
    uow.update(|state| {
        for name in ["ran", "ana"] {
            let player = Player {
                username: name.to_owned(),
                ..Player::default()
            };
            state.players.save(&player).expect("a player");
        }
    });
    for (id, name) in [(RAN, "Ran"), (ANA, "Ana")] {
        let account = serde_json::json!({"name": name, "id": format!("bnid-{id}")});
        vault
            .set(&tcg_plus_token(id), &format!("token-{id}"))
            .expect("kept");
        vault
            .set(&tcg_plus_account(id), &account.to_string())
            .expect("kept");
    }
    (window, vault)
}
