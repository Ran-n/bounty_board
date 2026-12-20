/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:19.932537
+ Revised: 	2026/12/20 13:05:18.481848
*/

//! The use cases the window is built on, one field each.

use super::{Adapters, Base, Entered, Looked, Watched};
use crate::{logging, paths::DataFolder, run_header};
use bounty_board_alerts::NotificationSetup;
use bounty_board_check::{
    Board, Diagnostics, ProductPictures, ProductWatch, Scheduler, StoreWatch,
};
use bounty_board_core::pictures::PictureReader;
use bounty_board_database::Database;
use bounty_board_entries::{AutoEntries, AutoEntryRules, StoreEntries};
use bounty_board_events::PrizePictures;
use bounty_board_licence::{Licence, LicenceChecks};
use bounty_board_map::TileSource;
use bounty_board_players::SavedPlayers;
use bounty_board_products::TicketPrices;
use bounty_board_settings::{Browsers, SettingsRepository, StartAtLogon};
use bounty_board_stores::{GeocodeVenues, StoreEventPages};
use bounty_board_ui_workspace::FromModel;
use bounty_board_update::{UpdateChecker, UpdateInstall};
use bounty_board_windows::tray::TrayBackend;
use std::{path::PathBuf, sync::Arc};

/// What every transaction begins from.
pub type Uow = Database;

/// The app behind the window.
#[derive(Clone)]
pub struct Services {
    pub board: Arc<Board<Uow>>,
    pub scheduler: Arc<Scheduler<Uow>>,
    pub settings: Arc<dyn SettingsRepository>,
    pub geocoding: Arc<GeocodeVenues<Uow>>,
    pub prices: Arc<TicketPrices<Uow>>,
    pub pictures: Arc<PrizePictures<Uow>>,
    pub players: Arc<SavedPlayers<Uow>>,
    pub stores: Arc<StoreWatch<Uow>>,
    pub store_pages: Arc<StoreEventPages>,
    pub products: Arc<ProductWatch<Uow>>,
    pub product_pictures: Arc<ProductPictures<Uow>>,
    pub entries: Arc<StoreEntries<Uow>>,
    pub auto_entries: Arc<AutoEntries<Uow>>,
    pub auto_entry_rules: Arc<AutoEntryRules<Uow>>,
    pub notification_setup: Arc<NotificationSetup<Uow>>,
    pub start_at_logon: Arc<StartAtLogon>,
    pub browsers: Arc<Browsers>,
    pub diagnostics: Arc<Diagnostics<Uow>>,
    pub licence: Arc<Licence>,
    pub licence_checks: Arc<LicenceChecks>,
    pub updates: Arc<UpdateChecker>,
    pub installs: UpdateInstall,
    pub tiles: Arc<dyn TileSource>,
    /// What a picture without a saved copy is read with.
    pub unsaved_pictures: Arc<dyn PictureReader>,
    pub tray: Arc<dyn TrayBackend>,
    /// Shown in the Settings tab.
    pub data_folder: PathBuf,
    pub log_folder: PathBuf,
}

impl Services {
    /// The part of them the window's own frame uses.
    pub fn for_the_frame(&self) -> bounty_board_ui_workspace::Services {
        let data = FromModel {
            board: self.board.clone(),
            scheduler: self.scheduler.clone(),
            auto_entries: self.auto_entries.clone(),
            installs: self.installs.clone(),
            licence: self.licence.clone(),
            licence_checks: self.licence_checks.clone(),
        };
        bounty_board_ui_workspace::Services {
            data: Arc::new(data),
            settings: self.settings.clone(),
            browsers: self.browsers.clone(),
            pictures: self.unsaved_pictures.clone(),
        }
    }
}

/// The use cases that were built for one another.
pub(super) struct Made {
    pub base: Base,
    pub watched: Watched,
    pub looked: Looked,
    pub entered: Entered,
    pub scheduler: Arc<Scheduler<Uow>>,
    pub licence: Arc<Licence>,
    pub updates: Arc<UpdateChecker>,
}

impl Made {
    /// With those that only the window uses.
    #[expect(
        clippy::too_many_lines,
        reason = "one line for each use case the window uses; nothing is decided here"
    )]
    pub fn into_services(self, folder: &DataFolder, adapters: Adapters) -> Services {
        let Base {
            uow,
            settings,
            clock,
        } = self.base;
        let setup = NotificationSetup::new(
            self.watched.dispatcher,
            adapters.accounts.vault,
            adapters.channels.chat_finder,
        );
        let system = adapters.system;
        let installs = UpdateInstall::new(
            system.downloader,
            system.installer,
            &folder.updates(),
            &adapters.version,
        );
        Services {
            board: Arc::new(Board::new(uow.clone(), settings.clone(), clock.clone())),
            scheduler: self.scheduler,
            geocoding: self.looked.geocoding,
            prices: self.looked.prices,
            pictures: self.looked.pictures,
            players: Arc::new(SavedPlayers::new(uow.clone(), clock.clone())),
            stores: self.watched.stores,
            store_pages: Arc::new(StoreEventPages::new(adapters.sources.store_details, clock)),
            products: self.watched.products,
            product_pictures: self.looked.product_pictures,
            entries: self.watched.entries,
            auto_entries: self.entered.arms,
            auto_entry_rules: self.entered.rules,
            notification_setup: Arc::new(setup),
            start_at_logon: Arc::new(StartAtLogon::new(system.autostart, settings.clone())),
            browsers: Arc::new(Browsers::new(system.browsers, settings.clone())),
            diagnostics: Arc::new(diagnostics(folder, uow, settings.clone())),
            licence_checks: Arc::new(LicenceChecks::new(self.licence.clone())),
            licence: self.licence,
            updates: self.updates,
            installs,
            tiles: adapters.sources.tiles,
            unsaved_pictures: adapters.pictures.unsaved,
            tray: system.tray,
            data_folder: folder.root().to_owned(),
            log_folder: folder.logs(),
            settings,
        }
    }
}

fn diagnostics(
    folder: &DataFolder,
    uow: Uow,
    settings: Arc<dyn SettingsRepository>,
) -> Diagnostics<Uow> {
    let root = folder.root().to_owned();
    let header = move || run_header::header_lines(&root, &logging::asked());
    Diagnostics::new(settings, uow, folder.logs(), Arc::new(header))
}
