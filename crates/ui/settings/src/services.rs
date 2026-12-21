/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:33.148063
+ Revised: 	2026/12/20 15:58:33.148063
*/

//! What the Settings tab needs of the model.

use bounty_board_alerts::{NotificationSetup, Notifications, NotifyError};
use bounty_board_check::{
    Board, Scheduler, StoreWatch, board::BoardWork, diagnostics::Diagnostics,
    diagnostics::DiagnosticsError, scheduler::SchedulerWork,
};
use bounty_board_core::{
    clock::Clock,
    geo::Coordinates,
    store::{Stats, StoreError, UnitOfWorkFactory},
};
use bounty_board_licence::Licence;
use bounty_board_settings::{
    Browsers, SettingsLocked, SettingsRepository, StartAtLogon,
    ports::{FolderOpener, SecretVaultError},
};
use bounty_board_stores::{GeocodeVenues, HomeError, TournamentVenues, Venues};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

/// A secret kept in the system's credential store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Secret {
    SmtpPassword,
    TelegramToken,
}

/// The model as the tab uses it. The first functions wait on something (the network, the database, the vault, a file)
/// and are called from background jobs only; the last three answer at once.
pub trait SettingsData: Send + Sync {
    /// The known stores' names, by ID.
    fn store_names(&self) -> Result<BTreeMap<i64, String>, StoreError>;
    /// Locates `place` and saves it as home; `None`, and nothing saved, when there is no such place.
    fn set_home(&self, place: &str) -> Result<Option<Coordinates>, HomeError>;
    /// The saved secret; empty when there is none.
    fn secret(&self, which: Secret) -> Result<String, SecretVaultError>;
    fn save_secret(&self, which: Secret, value: &str) -> Result<(), SecretVaultError>;
    /// The chat of the last message sent to the app's bot; empty when there is none.
    fn find_telegram_chat(&self) -> Result<String, NotifyError>;
    /// Writes the diagnostics zip.
    fn save_diagnostics(&self, target: &Path) -> Result<(), DiagnosticsError>;

    fn clear_home(&self) -> Result<(), SettingsLocked>;
    /// Whether the store is a favourite now.
    fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked>;
    /// Look the store events near home up now, in the background.
    fn search_stores(&self);
}

/// [`SettingsData`] on the use cases.
pub struct FromModel<F> {
    pub board: Arc<Board<F>>,
    pub stores: Arc<StoreWatch<F>>,
    pub geocoding: Arc<GeocodeVenues<F>>,
    pub notifications: Arc<NotificationSetup<F>>,
    pub diagnostics: Arc<Diagnostics<F>>,
    pub scheduler: Arc<Scheduler<F>>,
}

impl<F> SettingsData for FromModel<F>
where
    F: UnitOfWorkFactory + Send + Sync + 'static,
    F::Work: BoardWork + SchedulerWork + Venues + TournamentVenues + Notifications + Stats,
{
    fn store_names(&self) -> Result<BTreeMap<i64, String>, StoreError> {
        self.board.store_names()
    }

    fn set_home(&self, place: &str) -> Result<Option<Coordinates>, HomeError> {
        self.geocoding.set_home(place)
    }

    fn secret(&self, which: Secret) -> Result<String, SecretVaultError> {
        match which {
            Secret::SmtpPassword => self.notifications.smtp_password(),
            Secret::TelegramToken => self.notifications.telegram_token(),
        }
    }

    fn save_secret(&self, which: Secret, value: &str) -> Result<(), SecretVaultError> {
        match which {
            Secret::SmtpPassword => self.notifications.save_smtp_password(value),
            Secret::TelegramToken => self.notifications.save_telegram_token(value),
        }
    }

    fn find_telegram_chat(&self) -> Result<String, NotifyError> {
        self.notifications.find_telegram_chat()
    }

    fn save_diagnostics(&self, target: &Path) -> Result<(), DiagnosticsError> {
        self.diagnostics.build(target).map(drop)
    }

    fn clear_home(&self) -> Result<(), SettingsLocked> {
        self.geocoding.clear_home()
    }

    fn toggle_favourite(&self, store_id: i64) -> Result<bool, SettingsLocked> {
        self.stores.toggle_favourite(store_id)
    }

    fn search_stores(&self) {
        self.scheduler.trigger_stores_check();
    }
}

/// The app's folders, which the System section names and opens.
#[derive(Clone, Debug)]
pub struct Folders {
    pub data: PathBuf,
    pub logs: PathBuf,
}

/// What the tab is wired to.
#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn SettingsData>,
    pub settings: Arc<dyn SettingsRepository>,
    pub browsers: Arc<Browsers>,
    pub start_at_logon: Arc<StartAtLogon>,
    pub licence: Arc<Licence>,
    /// Says how long ago a check for a new version was, and the time a diagnostics file is named by.
    pub clock: Arc<dyn Clock>,
    /// Shows a folder in the PC's file manager.
    pub opener: Arc<dyn FolderOpener>,
    pub folders: Folders,
    /// What `LOG_LEVEL` says, which the Detailed log switch can't change; `None` when it isn't set.
    pub log_level: Option<String>,
}
