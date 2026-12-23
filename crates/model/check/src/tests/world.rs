/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:10.270753
+ Revised: 	2026/12/19 23:21:47.022416
*/

//! The world the use case tests run in (Python's `wired` fixture of `tests/conftest.py`): everything the app keeps
//! in memory, fakes for every outside port, and the use cases connected to them as the app connects them, with
//! the stand-ins a test may swap in where Python's tests monkeypatched.

pub mod seams;
pub mod sources;
pub mod uow;

use crate::board::Board;
use crate::check_site::{CheckSite, SiteCheckParts};
use crate::product_pictures::ProductPictures;
use crate::products::{ProductParts, ProductWatch};
use crate::scheduler::{Lookup, LookupFn, Lookups, Scheduler, SchedulerParts};
use crate::store_events::{EntryBook, StoreParts, StoreWatch};
use bounty_board_alerts::testing::FakeNotifier;
use bounty_board_alerts::{
    AlertPictures, DispatchSetup, Dispatcher, DueAlerts, NotificationRecord, Notifier,
    PersonalNotifier, PlayerAlerts, TimedAlerts,
};
use bounty_board_core::clock::Clock;
use bounty_board_core::testing::{EVENTS_URL, FakeClock, FakePictureFiles, start};
use bounty_board_entries::testing::{FakeSignInWindow, FakeTcgPlusApi, HookedVault};
use bounty_board_entries::{EntryPorts, StoreEntries};
use bounty_board_events::PrizePictures;
use bounty_board_players::SavedPlayers;
use bounty_board_products::TicketPrices;
use bounty_board_products::testing::FakeTicketPages;
use bounty_board_settings::testing::FakeSettings;
use bounty_board_settings::{Settings, SettingsRepository};
use bounty_board_stores::GeocodeVenues;
use bounty_board_stores::testing::FakeGeocoder;
use seams::{LookupSlot, SwitchCheck, SwitchDue, SwitchOutlet, SwitchVersions};
use sources::{ProductFeed, Site, StoreFeed};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use uow::CheckUow;

/// The use cases on the fakes.
pub struct World {
    pub uow: CheckUow,
    pub settings: Arc<FakeSettings>,
    pub clock: FakeClock,
    pub site: Arc<Site>,
    pub store_source: Arc<StoreFeed>,
    pub product_source: Arc<ProductFeed>,
    pub notifier: Arc<FakeNotifier>,
    pub geocoder: Arc<FakeGeocoder>,
    pub dispatcher: Arc<Dispatcher<CheckUow>>,
    pub outlet: Arc<SwitchOutlet>,
    pub timed: Arc<TimedAlerts<CheckUow>>,
    pub timed_switch: Arc<SwitchDue>,
    pub check: Arc<CheckSite<CheckUow>>,
    pub check_switch: Arc<SwitchCheck>,
    pub board: Board<CheckUow>,
    pub geocoding: Arc<GeocodeVenues<CheckUow>>,
    pub geocoding_switch: Arc<LookupSlot>,
    pub ticket_pages: Arc<FakeTicketPages>,
    pub prices_switch: Arc<LookupSlot>,
    pub picture_files: Arc<FakePictureFiles>,
    pub product_picture_files: Arc<FakePictureFiles>,
    pub product_pictures: Arc<ProductPictures<CheckUow>>,
    pub products: Arc<ProductWatch<CheckUow>>,
    pub stores: Arc<StoreWatch<CheckUow>>,
    pub tcg_plus: Arc<FakeTcgPlusApi>,
    pub vault: Arc<HookedVault>,
    pub entries: Arc<StoreEntries<CheckUow>>,
    pub players: SavedPlayers<CheckUow>,
    pub scheduler: Arc<Scheduler<CheckUow>>,
    /// Whether the app may work (licensed); yes unless a test says otherwise.
    pub allowed: Arc<AtomicBool>,
    pub versions: Arc<SwitchVersions>,
}

/// The outside pieces, built first.
struct Fakes {
    uow: CheckUow,
    settings: Arc<FakeSettings>,
    clock: FakeClock,
    notifier: Arc<FakeNotifier>,
    player_email: Arc<FakeNotifier>,
    player_telegram: Arc<FakeNotifier>,
    tcg_plus: Arc<FakeTcgPlusApi>,
    sign_in_window: Arc<FakeSignInWindow>,
    vault: Arc<HookedVault>,
}

impl Fakes {
    fn new() -> Self {
        Self {
            uow: CheckUow::default(),
            settings: Arc::new(FakeSettings::default()),
            clock: FakeClock::new(start()),
            notifier: Arc::new(FakeNotifier::new("fake")),
            player_email: Arc::new(FakeNotifier::new("email")),
            player_telegram: Arc::new(FakeNotifier::new("telegram")),
            tcg_plus: Arc::new(FakeTcgPlusApi::default()),
            sign_in_window: Arc::new(FakeSignInWindow::default()),
            vault: Arc::new(HookedVault::default()),
        }
    }

    fn settings(&self) -> Arc<dyn SettingsRepository> {
        self.settings.clone()
    }

    fn clock(&self) -> Arc<dyn Clock> {
        Arc::new(self.clock.clone())
    }

    fn entries(&self) -> Arc<StoreEntries<CheckUow>> {
        let ports = EntryPorts {
            api: self.tcg_plus.clone(),
            window: self.sign_in_window.clone(),
            vault: self.vault.clone(),
        };
        Arc::new(StoreEntries::new(ports, self.uow.clone(), self.clock()))
    }

    fn dispatcher(&self, entries: &Arc<StoreEntries<CheckUow>>) -> Arc<Dispatcher<CheckUow>> {
        let personal: Vec<Arc<dyn PersonalNotifier>> =
            vec![self.player_email.clone(), self.player_telegram.clone()];
        let players = PlayerAlerts::new(self.uow.clone(), personal, entries.clone());
        let notifiers: Vec<Arc<dyn Notifier>> = vec![self.notifier.clone()];
        let setup = DispatchSetup {
            notifiers,
            settings: self.settings(),
            clock: self.clock(),
            fallback_link: EVENTS_URL.to_owned(),
        };
        let dispatcher = Dispatcher::new(self.uow.clone(), setup)
            .with_players(Arc::new(players))
            .with_pictures(Arc::new(AlertPictures::new(self.uow.clone())));
        Arc::new(dispatcher)
    }
}

/// What the scheduler's background lookups run.
struct LookupPieces {
    entries: Arc<StoreEntries<CheckUow>>,
    geocoding: Arc<GeocodeVenues<CheckUow>>,
    geocoding_switch: Arc<LookupSlot>,
    prices: Arc<TicketPrices<CheckUow>>,
    prices_switch: Arc<LookupSlot>,
    pictures: Arc<PrizePictures<CheckUow>>,
    product_pictures: Arc<ProductPictures<CheckUow>>,
}

impl LookupPieces {
    /// Connected as the app connects them.
    fn wired(&self) -> Lookups {
        let entries = self.entries.clone();
        let (geocoding, geocode_switch) = (self.geocoding.clone(), self.geocoding_switch.clone());
        let (prices, prices_switch) = (self.prices.clone(), self.prices_switch.clone());
        let pictures = self.pictures.clone();
        let product_pictures = self.product_pictures.clone();
        let geocoding: LookupFn = Arc::new(move |stop| match geocode_switch.get() {
            Some(stand_in) => stand_in(stop),
            None => geocoding.fill_missing(stop),
        });
        let prices: LookupFn = Arc::new(move |stop| match prices_switch.get() {
            Some(stand_in) => stand_in(stop),
            None => prices.refresh(stop),
        });
        Lookups {
            first: vec![Lookup::new("TCG+ entries", move |stop| {
                Ok(usize::from(entries.refresh(Some(stop))))
            })],
            geocoding,
            prices,
            pictures: Arc::new(move |stop| pictures.fill_missing(stop)),
            also: vec![Lookup::new("product pictures", move |stop| {
                product_pictures.fill_missing(stop)
            })],
        }
    }
}

impl World {
    #[expect(
        clippy::too_many_lines,
        reason = "the whole world wired in one place, as conftest.py does"
    )]
    pub fn new() -> Self {
        let fakes = Fakes::new();
        let uow = fakes.uow.clone();
        let entries = fakes.entries();
        let site = Arc::new(Site::default());
        let store_source = Arc::new(StoreFeed::default());
        let product_source = Arc::new(ProductFeed::default());
        let entry_book: Arc<dyn EntryBook> = entries.clone();
        let stores = Arc::new(StoreWatch::new(
            uow.clone(),
            StoreParts {
                source: store_source.clone(),
                settings: fakes.settings(),
                clock: fakes.clock(),
                entries: entry_book,
            },
        ));
        let products = Arc::new(ProductWatch::new(
            uow.clone(),
            ProductParts {
                source: product_source.clone(),
                settings: fakes.settings(),
                clock: fakes.clock(),
            },
        ));
        let dispatcher = fakes.dispatcher(&entries);
        let outlet = Arc::new(SwitchOutlet {
            real: dispatcher.clone(),
            replaced: Default::default(),
        });
        let also: Vec<Arc<dyn DueAlerts>> = vec![stores.clone(), products.clone()];
        let timed =
            Arc::new(TimedAlerts::new(uow.clone(), fakes.settings(), fakes.clock()).also(also));
        let timed_switch = Arc::new(SwitchDue {
            real: timed.clone(),
            replaced: Default::default(),
        });
        let check = Arc::new(CheckSite::new(
            uow.clone(),
            SiteCheckParts {
                source: site.clone(),
                stores: stores.clone(),
                products: products.clone(),
                outlet: outlet.clone(),
                timed: timed_switch.clone(),
                settings: fakes.settings(),
                clock: fakes.clock(),
            },
        ));
        let check_switch = Arc::new(SwitchCheck {
            real: check.clone(),
            replaced: Default::default(),
        });
        let geocoder = Arc::new(FakeGeocoder::default());
        let geocoding = Arc::new(GeocodeVenues::new(
            Arc::new(uow.clone()),
            geocoder.clone(),
            fakes.settings(),
            fakes.clock(),
        ));
        let ticket_pages = Arc::new(FakeTicketPages::default());
        let prices = Arc::new(TicketPrices::new(
            uow.clone(),
            ticket_pages.clone(),
            fakes.clock(),
        ));
        let picture_files = Arc::new(FakePictureFiles::default());
        let pictures = Arc::new(PrizePictures::new(uow.clone(), picture_files.clone()));
        let product_picture_files = Arc::new(FakePictureFiles::default());
        let product_pictures = Arc::new(ProductPictures::new(
            uow.clone(),
            product_picture_files.clone(),
            products.clone(),
        ));
        let lookups = LookupPieces {
            entries: entries.clone(),
            geocoding: geocoding.clone(),
            geocoding_switch: Arc::default(),
            prices: prices.clone(),
            prices_switch: Arc::default(),
            pictures: pictures.clone(),
            product_pictures: product_pictures.clone(),
        };
        let allowed = Arc::new(AtomicBool::new(true));
        let versions = Arc::new(SwitchVersions::default());
        let gate = allowed.clone();
        let scheduler = Arc::new(Scheduler::new(
            uow.clone(),
            SchedulerParts {
                check: check_switch.clone(),
                timed: timed_switch.clone(),
                outlet: outlet.clone(),
                products: products.clone(),
                stores: stores.clone(),
                lookups: lookups.wired(),
                settings: fakes.settings(),
                clock: fakes.clock(),
                allowed: Arc::new(move || gate.load(Ordering::SeqCst)),
                updates: Some(versions.clone()),
                tick: Duration::from_millis(10),
            },
        ));
        Self {
            board: Board::new(uow.clone(), fakes.settings(), fakes.clock()),
            players: SavedPlayers::new(uow.clone(), fakes.clock()),
            uow,
            settings: fakes.settings,
            clock: fakes.clock,
            site,
            store_source,
            product_source,
            notifier: fakes.notifier,
            geocoder,
            dispatcher,
            outlet,
            timed,
            timed_switch,
            check,
            check_switch,
            geocoding,
            geocoding_switch: lookups.geocoding_switch,
            ticket_pages,
            prices_switch: lookups.prices_switch,
            picture_files,
            product_picture_files,
            product_pictures,
            products,
            stores,
            tcg_plus: fakes.tcg_plus,
            vault: fakes.vault,
            entries,
            scheduler,
            allowed,
            versions,
        }
    }

    /// Changes the settings.
    pub fn update(&self, mut change: impl FnMut(&mut Settings)) {
        self.settings
            .update(&mut change)
            .unwrap_or_else(|locked| panic!("the fake settings refused a change: {locked}"));
    }

    /// The settings in use.
    pub fn current(&self) -> Arc<Settings> {
        self.settings.current()
    }

    /// The logged alerts, newest first.
    pub fn notifications(&self) -> Vec<NotificationRecord> {
        self.board.notifications().expect("the notification log")
    }

    /// The kinds of the logged alerts, newest first.
    pub fn kinds(&self) -> Vec<String> {
        self.notifications().into_iter().map(|n| n.kind).collect()
    }

    /// One check, which must not fail.
    pub fn run_check(&self) -> crate::check_site::CheckReport {
        self.check.check().expect("a check")
    }
}

impl Drop for World {
    /// As the app's close: background lookups a check started end before the world goes.
    fn drop(&mut self) {
        self.scheduler.stop(Duration::from_secs(5));
        let ended = self.scheduler.wait_for_lookups(Duration::ZERO);
        if !std::thread::panicking() {
            assert!(ended, "the background lookups ended with the scheduler");
        }
    }
}
