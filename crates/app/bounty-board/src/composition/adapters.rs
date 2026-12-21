/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:19.819596
+ Revised: 	2026/12/21 14:16:45.937396
*/

//! The adapters the use cases are given, by what they reach.

use bounty_board_alerts::{ChatFinder, Notifier, PersonalNotifier};
use bounty_board_core::{
    clock::Clock,
    pictures::{PictureFiles, PictureReader},
};
use bounty_board_entries::{SignInWindow, TcgPlusAccountApi};
use bounty_board_events::EventSource;
use bounty_board_licence::{LicenceConfig, LicencePorts};
use bounty_board_map::TileSource;
use bounty_board_products::{ProductSource, TicketPages};
use bounty_board_settings::{Autostart, BrowserCatalog, SecretVault, ports::FolderOpener};
use bounty_board_stores::{Geocoder, StoreEventDetailSource, StoreEventSource};
use bounty_board_update::{ReleaseFeed, UpdateDownloader, UpdateInstaller};
use bounty_board_windows::tray::TrayBackend;
use std::{sync::Arc, time::Duration};

/// Everything outside the app, behind the model's ports.
pub struct Adapters {
    pub sources: Sources,
    pub accounts: Accounts,
    pub channels: Channels,
    pub pictures: Pictures,
    pub system: System,
    pub clock: Arc<dyn Clock>,
    pub licence_config: LicenceConfig,
    /// The running version, which releases are compared with.
    pub version: String,
    /// How often the scheduler looks for something due.
    pub tick: Duration,
    /// The system's language as a locale tag (`es_ES`), which the language setting "System" follows; `None` keeps
    /// the one already configured (the demo's, so its runs don't follow this PC's).
    pub system_language: Option<String>,
    /// What the shutdown ends just before the scheduler stops, in this order.
    pub halts: Vec<Halt>,
}

/// A shutdown step that ends what a lookup may still be waiting on (a page window, the wait before a read is tried
/// again), so the scheduler's lookups return before its stop runs out of time.
#[derive(Clone)]
pub struct Halt {
    pub name: &'static str,
    pub run: Arc<dyn Fn() + Send + Sync>,
}

/// What is read from the web.
pub struct Sources {
    pub site: Arc<dyn EventSource>,
    pub products: Arc<dyn ProductSource>,
    pub ticket_pages: Arc<dyn TicketPages>,
    pub store_events: Arc<dyn StoreEventSource>,
    pub store_details: Arc<dyn StoreEventDetailSource>,
    pub geocoder: Arc<dyn Geocoder>,
    pub tiles: Arc<dyn TileSource>,
    pub releases: Arc<dyn ReleaseFeed>,
}

/// Who the user and the players are elsewhere, and where that is kept.
pub struct Accounts {
    pub tcg_plus: Arc<dyn TcgPlusAccountApi>,
    pub sign_in: Arc<dyn SignInWindow>,
    pub vault: Arc<dyn SecretVault>,
    pub licence: LicencePorts,
}

/// Where alerts go.
pub struct Channels {
    pub notifiers: Vec<Arc<dyn Notifier>>,
    /// Those of them that also reach a player at their own address.
    pub personal: Vec<Arc<dyn PersonalNotifier>>,
    pub chat_finder: Arc<dyn ChatFinder>,
}

/// The pictures kept beside the database, and those that aren't yet.
pub struct Pictures {
    pub prizes: Arc<dyn PictureFiles>,
    pub products: Arc<dyn PictureFiles>,
    /// What the window reads a picture with that isn't kept yet.
    pub unsaved: Arc<dyn PictureReader>,
}

/// The PC itself.
pub struct System {
    pub autostart: Arc<dyn Autostart>,
    pub browsers: Arc<dyn BrowserCatalog>,
    pub tray: Arc<dyn TrayBackend>,
    pub downloader: Arc<dyn UpdateDownloader>,
    pub installer: Arc<dyn UpdateInstaller>,
    /// Shows the app's own folders (Settings, System).
    pub folders: Arc<dyn FolderOpener>,
}
