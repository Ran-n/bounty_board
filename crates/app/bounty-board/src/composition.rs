/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:19.759064
+ Revised: 	2026/12/27 12:16:05.869937
*/

//! The use cases, wired: what they share (the database, the settings file, the clock) and the adapters behind their
//! ports, which this module is given and never names. The app hands it the real ones, the UI tests' demo the made-up
//! ones ([`crate::demo`]), so both run the same app.

mod adapters;
mod real;
mod running;
mod services;
mod updater;

pub use adapters::{Accounts, Adapters, Channels, Halt, Pictures, Sources, System};
/// A reach of this computer only, and a scratch data folder, for the tests of a person's start.
#[cfg(test)]
pub(crate) use real::tests::{nowhere, scratch};
pub use real::{
    Ground, LICENCE_FILE, LICENCE_PRODUCT, Names, Reach, RealError, Variables, device_name, open,
    open_on, platform_name, sign_in_look, updater_on,
};
pub use running::{Starting, close, follow_language, hold, start};
pub use services::{Services, Uow};
pub use updater::Updater;

use crate::{logging, paths::DataFolder};
use bounty_board_alerts::{AlertPictures, DispatchSetup, Dispatcher, PlayerAlerts, TimedAlerts};
use bounty_board_check::{
    CheckSite, EntryBook, Lookup, Lookups, ProductPictures, ProductWatch, Scheduler,
    SchedulerParts, SiteCheckParts, StoreWatch, products::ProductParts, scheduler::Allowed,
    store_events::StoreParts,
};
use bounty_board_core::clock::Clock;
use bounty_board_database::OpenError;
use bounty_board_entries::{
    AutoEntries, AutoEntryParts, AutoEntryRules, EntryError, EntryPorts, RuleParts, StoreEntries,
};
use bounty_board_events::PrizePictures;
use bounty_board_licence::Licence;
use bounty_board_products::TicketPrices;
use bounty_board_settings::{JsonSettingsRepository, SettingsRepository};
use bounty_board_stores::GeocodeVenues;
use bounty_board_update::UpdateWatch;
use std::sync::Arc;

/// Why the app could not be put together.
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error(transparent)]
    Database(#[from] OpenError),
    #[error("the automatic entries couldn't be read: {0}")]
    Entries(#[from] EntryError),
}

/// What every use case is built with.
struct Base {
    uow: Uow,
    settings: Arc<dyn SettingsRepository>,
    clock: Arc<dyn Clock>,
}

/// The lists the app watches, who is entered in what, and who is told.
struct Watched {
    entries: Arc<StoreEntries<Uow>>,
    stores: Arc<StoreWatch<Uow>>,
    products: Arc<ProductWatch<Uow>>,
    /// Tells the user and the players of what changed.
    dispatcher: Arc<Dispatcher<Uow>>,
}

/// What runs after a check, in the background.
struct Looked {
    geocoding: Arc<GeocodeVenues<Uow>>,
    prices: Arc<TicketPrices<Uow>>,
    pictures: Arc<PrizePictures<Uow>>,
    product_pictures: Arc<ProductPictures<Uow>>,
}

/// The players entered by themselves, and by which rules.
struct Entered {
    arms: Arc<AutoEntries<Uow>>,
    rules: Arc<AutoEntryRules<Uow>>,
}

/// The app's use cases on the data in `folder` and on `adapters`. Nothing runs yet ([`start`]).
pub fn build(folder: &DataFolder, adapters: Adapters) -> Result<Services, BuildError> {
    let base = Base {
        uow: Uow::open(folder.database())?,
        settings: Arc::new(JsonSettingsRepository::open(folder.settings())),
        clock: adapters.clock.clone(),
    };
    follow_language(&base.settings, adapters.system_language.as_deref());
    logging::follow_detailed_log(&base.settings);
    let licence = Arc::new(Licence::new(
        adapters.licence_config.clone(),
        adapters.accounts.licence.clone(),
    ));
    let watched = base.watched(&adapters);
    let looked = base.looked(&adapters, &watched.products);
    let entered = base.entered(&watched, &licence)?;
    let updates = updater::checker(&adapters, base.settings.clone(), base.clock.clone());
    // A build from source is updated with git and a new build: nothing asks the forges for it by itself
    // (docs/design-decisions.md, "A build from source offers nothing about new versions").
    let released = adapters.system.installer.app_folder().is_some();
    let update_watch = released.then(|| Arc::new(UpdateWatch::new(updates.clone(), adapters.tick)));
    let parts = SchedulerParts {
        allowed: while_licensed(&licence),
        ..base.scheduled(&adapters, &watched, &looked)
    };
    let scheduler = Arc::new(Scheduler::new(base.uow.clone(), parts));
    let arms = Arc::clone(&entered.arms);
    scheduler.subscribe(move || arms.rules_due()); // a check may have listed events the rules match
    let made = services::Made {
        base,
        watched,
        looked,
        entered,
        scheduler,
        licence,
        updates,
        update_watch,
    };
    tracing::info!(target: "bounty_board::composition", "services built (database {})", folder.database().display());
    Ok(made.into_services(folder, adapters))
}

fn while_licensed(licence: &Arc<Licence>) -> Allowed {
    let licence = Arc::clone(licence);
    Arc::new(move || licence.status().licensed())
}

impl Base {
    fn watched(&self, adapters: &Adapters) -> Watched {
        let ports = EntryPorts {
            api: adapters.accounts.tcg_plus.clone(),
            window: adapters.accounts.sign_in.clone(),
            vault: adapters.accounts.vault.clone(),
        };
        let (uow, clock) = (&self.uow, &self.clock);
        let entries = Arc::new(StoreEntries::new(ports, uow.clone(), clock.clone()));
        let book: Arc<dyn EntryBook> = entries.clone();
        let stores = StoreParts {
            source: adapters.sources.store_events.clone(),
            settings: self.settings.clone(),
            clock: clock.clone(),
            entries: book,
        };
        let products = ProductParts {
            source: adapters.sources.products.clone(),
            settings: self.settings.clone(),
            clock: clock.clone(),
        };
        Watched {
            dispatcher: self.dispatcher(adapters, &entries),
            entries,
            stores: Arc::new(StoreWatch::new(uow.clone(), stores)),
            products: Arc::new(ProductWatch::new(uow.clone(), products)),
        }
    }

    fn dispatcher(
        &self,
        adapters: &Adapters,
        entries: &Arc<StoreEntries<Uow>>,
    ) -> Arc<Dispatcher<Uow>> {
        let personal = adapters.channels.personal.clone();
        let players = PlayerAlerts::new(self.uow.clone(), personal, entries.clone());
        let setup = DispatchSetup {
            notifiers: adapters.channels.notifiers.clone(),
            settings: self.settings.clone(),
            clock: self.clock.clone(),
            fallback_link: adapters.sources.site.events_url().to_owned(),
        };
        let dispatcher = Dispatcher::new(self.uow.clone(), setup)
            .with_players(Arc::new(players))
            .with_pictures(Arc::new(AlertPictures::new(self.uow.clone())));
        Arc::new(dispatcher)
    }

    fn looked(&self, adapters: &Adapters, products: &Arc<ProductWatch<Uow>>) -> Looked {
        let (sources, pictures) = (&adapters.sources, &adapters.pictures);
        let uow = &self.uow;
        Looked {
            geocoding: Arc::new(GeocodeVenues::new(
                Arc::new(uow.clone()),
                sources.geocoder.clone(),
                self.settings.clone(),
                self.clock.clone(),
            )),
            prices: Arc::new(TicketPrices::new(
                uow.clone(),
                sources.ticket_pages.clone(),
                self.clock.clone(),
            )),
            pictures: Arc::new(PrizePictures::new(uow.clone(), pictures.prizes.clone())),
            product_pictures: Arc::new(ProductPictures::new(
                uow.clone(),
                pictures.products.clone(),
                products.clone(),
            )),
        }
    }

    fn entered(&self, watched: &Watched, licence: &Arc<Licence>) -> Result<Entered, EntryError> {
        let parts = AutoEntryParts {
            entries: watched.entries.clone(),
            alerts: watched.dispatcher.clone(),
            clock: self.clock.clone(),
        };
        let allowed = while_licensed(licence);
        let arms = Arc::new(AutoEntries::with(self.uow.clone(), parts, allowed, None)?);
        let (arm, due) = (Arc::downgrade(&arms), Arc::downgrade(&arms));
        let rules = RuleParts {
            entries: watched.entries.clone(),
            arm: Arc::new(move |player, event| {
                arm.upgrade()
                    .map_or(Ok(None), |arms| arms.arm(player, event))
            }),
            changed: Arc::new(move || {
                if let Some(arms) = due.upgrade() {
                    arms.rules_due();
                }
            }),
            settings: self.settings.clone(),
            clock: self.clock.clone(),
        };
        let rules = Arc::new(AutoEntryRules::new(self.uow.clone(), rules));
        let followed = Arc::clone(&rules);
        arms.follow_rules(Box::new(move || followed.apply()));
        Ok(Entered { arms, rules })
    }

    /// The scheduler's parts, without a licence to hold it or new versions to look for.
    fn scheduled(&self, adapters: &Adapters, watched: &Watched, looked: &Looked) -> SchedulerParts {
        let (stores, products) = (&watched.stores, &watched.products);
        let dispatcher = &watched.dispatcher;
        let timed = TimedAlerts::new(self.uow.clone(), self.settings.clone(), self.clock.clone())
            .also(vec![stores.clone(), products.clone()]);
        let timed = Arc::new(timed);
        let check = SiteCheckParts {
            source: adapters.sources.site.clone(),
            stores: stores.clone(),
            products: products.clone(),
            outlet: dispatcher.clone(),
            timed: timed.clone(),
            settings: self.settings.clone(),
            clock: self.clock.clone(),
        };
        SchedulerParts {
            check: Arc::new(CheckSite::new(self.uow.clone(), check)),
            timed,
            outlet: dispatcher.clone(),
            products: products.clone(),
            stores: stores.clone(),
            lookups: looked.lookups(&watched.entries),
            settings: self.settings.clone(),
            clock: self.clock.clone(),
            allowed: bounty_board_check::scheduler::always(),
            tick: adapters.tick,
        }
    }
}

impl Looked {
    /// What a check is followed by, who is entered first: the other lookups take longer.
    fn lookups(&self, entries: &Arc<StoreEntries<Uow>>) -> Lookups {
        let entries = entries.clone();
        let (geocoding, prices) = (self.geocoding.clone(), self.prices.clone());
        let (pictures, product_pictures) = (self.pictures.clone(), self.product_pictures.clone());
        Lookups {
            first: vec![Lookup::new("TCG+ entries", move |stop| {
                Ok(usize::from(entries.refresh(Some(stop))))
            })],
            geocoding: Arc::new(move |stop| geocoding.fill_missing(stop)),
            prices: Arc::new(move |stop| prices.refresh(stop)),
            pictures: Arc::new(move |stop| pictures.fill_missing(stop)),
            also: vec![Lookup::new("product pictures", move |stop| {
                product_pictures.fill_missing(stop)
            })],
        }
    }
}
