/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 03:55:25.062118
+ Revised: 	2026/12/21 04:15:44.863159
*/

//! The model's use cases over in-memory stores, for the tab's [`FromModel`]: everything the board, the scheduler and
//! the store watch keep, and transactions over it; the scheduler is built but never started.

use super::made_up::World;
use crate::FromModel;
use bounty_board_alerts::{Alert, NotificationLog, Notifications, testing::MemoryNotificationLog};
use bounty_board_check::{
    AlertOutlet, Board, CheckReport, EntryBook, Lookups, Scheduler, SchedulerParts, SiteCheck,
    SourceRefresh, SourceUpdate, StoreWatch, TimedSource, store_events::StoreParts,
};
use bounty_board_core::{
    clock::Clock,
    diff::Diff,
    events::Regional,
    geo::{Coordinates, Place},
    store::{RunLog, Runs, StoreError, UnitOfWork, UnitOfWorkFactory},
    testing::{MemoryRunLog, regional, start},
};
use bounty_board_events::{
    EventStore, Events, PrizeStore, Prizes,
    testing::{MemoryEventStore, MemoryPrizeStore, MemoryUow, MemoryWork},
};
use bounty_board_players::{
    Attendance, AttendanceStore, PlayerStore, Players, SavedPlayers, testing::MemoryPlayers,
};
use bounty_board_products::{
    Prices, ProductStore, Products, TicketPriceStore,
    testing::{MemoryProductStore, MemoryTicketPriceStore},
};
use bounty_board_settings::SettingsRepository;
use bounty_board_stores::{
    GeocodeVenues, StoreEventStore, StoreEvents, TournamentVenues, VenueCache, Venues,
    testing::{
        FakeGeocoder, FakeStoreSource,
        memory::{MemoryStoreEvents, MemoryVenues},
        store_event,
    },
};
use std::{sync::Arc, time::Duration};

/// The run log, which a copy of the stores carries along.
#[derive(Debug, Default)]
struct RunLogCopy(MemoryRunLog);

impl Clone for RunLogCopy {
    fn clone(&self) -> Self {
        Self(MemoryRunLog {
            runs: self.0.runs.clone(),
        })
    }
}

/// Everything the board, the scheduler and the store watch keep.
#[derive(Debug, Clone, Default)]
struct Stored {
    events: MemoryEventStore,
    prizes: MemoryPrizeStore,
    players: MemoryPlayers,
    notifications: MemoryNotificationLog,
    store_events: MemoryStoreEvents,
    venues: MemoryVenues,
    products: MemoryProductStore,
    prices: MemoryTicketPriceStore,
    runs: RunLogCopy,
}

/// Transactions over [`Stored`].
#[derive(Clone, Default)]
pub struct Uow(MemoryUow<Stored>);

impl UnitOfWorkFactory for Uow {
    type Work = Work;

    fn begin(&self) -> Result<Work, StoreError> {
        self.0.begin().map(Work)
    }
}

pub struct Work(MemoryWork<Stored>);

impl UnitOfWork for Work {
    fn commit(self) -> Result<(), StoreError> {
        self.0.commit()
    }
}

impl Events for Work {
    fn events(&mut self) -> &mut dyn EventStore {
        &mut self.0.state.events
    }
}

impl Prizes for Work {
    fn prizes(&mut self) -> &mut dyn PrizeStore {
        &mut self.0.state.prizes
    }
}

impl Players for Work {
    fn players(&mut self) -> &mut dyn PlayerStore {
        &mut self.0.state.players
    }
}

impl Attendance for Work {
    fn attendance(&mut self) -> &mut dyn AttendanceStore {
        &mut self.0.state.players
    }
}

impl Notifications for Work {
    fn notifications(&mut self) -> &mut dyn NotificationLog {
        &mut self.0.state.notifications
    }
}

impl StoreEvents for Work {
    fn store_events(&mut self) -> &mut dyn StoreEventStore {
        &mut self.0.state.store_events
    }
}

impl Venues for Work {
    fn venues(&mut self) -> &mut dyn VenueCache {
        &mut self.0.state.venues
    }
}

impl TournamentVenues for Work {
    fn tournament_venues(&mut self) -> Result<Vec<String>, StoreError> {
        let tracked = self.0.state.events.regionals()?;
        Ok(tracked.into_iter().map(|t| t.regional.venue).collect())
    }
}

impl Products for Work {
    fn products(&mut self) -> &mut dyn ProductStore {
        &mut self.0.state.products
    }
}

impl Prices for Work {
    fn prices(&mut self) -> &mut dyn TicketPriceStore {
        &mut self.0.state.prices
    }
}

impl Runs for Work {
    fn runs(&mut self) -> &mut dyn RunLog {
        &mut self.0.state.runs.0
    }
}

/// What the scheduler would run: it is never started here, so none of it is called.
struct NeverRun;

const NEVER: &str = "the scheduler is never started in the map's tests";

impl SiteCheck for NeverRun {
    fn run(&self) -> Result<CheckReport, StoreError> {
        panic!("{NEVER}")
    }
}

impl TimedSource for NeverRun {
    fn due(&self) -> Result<Vec<Alert>, StoreError> {
        panic!("{NEVER}")
    }
}

impl AlertOutlet for NeverRun {
    fn dispatch(&self, _: Vec<Alert>) -> Result<(), StoreError> {
        panic!("{NEVER}")
    }

    fn record(&self, _: &[Alert]) -> Result<(), StoreError> {
        panic!("{NEVER}")
    }
}

impl SourceRefresh for NeverRun {
    fn update(&self) -> Result<SourceUpdate, StoreError> {
        panic!("{NEVER}")
    }
}

impl EntryBook for NeverRun {
    fn entered_by_anyone(&self, _: i64) -> bool {
        false
    }
}

/// The scheduler over `uow`, built and never started: asking it for a store search only marks one as due.
fn idle_scheduler(
    uow: &Uow,
    settings: &Arc<dyn SettingsRepository>,
    clock: &Arc<dyn Clock>,
) -> Arc<Scheduler<Uow>> {
    let never = Arc::new(NeverRun);
    let parts = SchedulerParts {
        check: never.clone(),
        timed: never.clone(),
        outlet: never.clone(),
        products: never.clone(),
        stores: never,
        lookups: Lookups {
            first: Vec::new(),
            geocoding: Arc::new(|_| Ok(0)),
            prices: Arc::new(|_| Ok(0)),
            pictures: Arc::new(|_| Ok(0)),
            also: Vec::new(),
        },
        settings: Arc::clone(settings),
        clock: Arc::clone(clock),
        allowed: Arc::new(|| true),
        updates: None,
        tick: Duration::from_secs(60),
    };
    Arc::new(Scheduler::new(uow.clone(), parts))
}

/// The model's use cases over `uow`, with `world`'s settings and clock.
pub fn model(uow: &Uow, world: &World) -> (FromModel<Uow>, Arc<Scheduler<Uow>>) {
    let (settings, clock) = (
        Arc::clone(&world.settings) as Arc<dyn SettingsRepository>,
        Arc::new(world.clock.clone()) as Arc<dyn Clock>,
    );
    let scheduler = idle_scheduler(uow, &settings, &clock);
    let stores = StoreParts {
        source: Arc::new(FakeStoreSource::default()),
        settings: settings.clone(),
        clock: clock.clone(),
        entries: Arc::new(NeverRun),
    };
    let data = FromModel {
        board: Arc::new(Board::new(uow.clone(), settings.clone(), clock.clone())),
        players: Arc::new(SavedPlayers::new(uow.clone(), clock.clone())),
        places: Arc::new(GeocodeVenues::new(
            Arc::new(uow.clone()),
            Arc::new(FakeGeocoder::default()),
            settings,
            clock,
        )),
        scheduler: Arc::clone(&scheduler),
        stores: Arc::new(StoreWatch::new(uow.clone(), stores)),
    };
    (data, scheduler)
}

/// A Regional in Porto, located, and Dragon Cards' event near home, as a check and a search left them.
pub fn stocked() -> Uow {
    let uow = Uow::default();
    uow.0.update(|stored| {
        let porto = Regional {
            date_text: "October 10, 2026".to_owned(),
            venue: "Porto, Portugal".to_owned(),
            ..regional()
        };
        stored.events.add_regional(porto, start());
        let place = Place {
            coordinates: Coordinates::new(41.15, -8.61),
            country: "PT".to_owned(),
        };
        stored
            .venues
            .put("Porto, Portugal", Some(&place), start())
            .expect("kept");
        let found = Diff {
            added: vec![store_event(1)],
            ..Diff::default()
        };
        stored
            .store_events
            .apply_diff(&found, start())
            .expect("stored");
    });
    uow
}
