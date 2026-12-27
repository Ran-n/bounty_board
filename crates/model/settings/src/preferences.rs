/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.975468
+ Revised: 	2026/12/27 12:16:09.322946
*/

//! User settings, plus the window state worth keeping between runs (filters, tab, window placement: see
//! [`crate::view_state`]). Secrets (SMTP password, Telegram token) are not here: they live in the OS credential
//! store ([`crate::ports::SecretVault`]).
//!
//! Every field is read from and written to `settings.json` under its Python name, in the Python order, with the
//! Python defaults; a field missing from a file takes its default and a name the app doesn't know is ignored.

use crate::alert_settings::{AlertSettings, StoreEventSettings};
use crate::channels::{EmailSettings, TelegramSettings};
use crate::home::HomeLocation;
use crate::view_state::ViewState;
use bounty_board_core::text;
use serde::{Deserialize, Serialize};

/// The regions the official site lists tournaments in.
pub const KNOWN_REGIONS: [&str; 5] = [
    "Europe",
    "North America",
    "Oceania",
    "Latin America",
    "Middle East",
];
/// The `regions` entry that follows every region.
pub const ALL_REGIONS: &str = "*";

/// The app's own updates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSettings {
    /// Look for a new version of the app at every start and every hour.
    pub check: bool,
    /// The version the user chose to skip (`0.16.0`); only a newer one is offered again. Empty = none.
    pub skipped: String,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check: true,
            skipped: String::new(),
        }
    }
}

/// Everything the user chose, as `settings.json` keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the switches of settings.json, one field each"
)]
pub struct Settings {
    pub regions: Vec<String>,
    pub event_keywords: Vec<String>,
    pub remind_days_before: i64,
    /// Days before a product comes out to remind; 0 = only the release day alert.
    pub release_remind_days_before: i64,
    pub check_interval_hours: i64,
    pub registration_lead_minutes: i64,
    pub toast_enabled: bool,
    pub alerts: AlertSettings,
    pub email: EmailSettings,
    pub telegram: TelegramSettings,
    pub home: HomeLocation,
    pub stores: StoreEventSettings,
    pub start_at_logon: bool,
    /// Closing the window hides it to the tray instead of quitting.
    pub close_to_tray: bool,
    pub theme: String,
    /// Language code (`en`, `es`...); empty = follow the system language.
    pub language: String,
    /// Registry key of the browser that opens links (StartMenuInternet); empty = the Windows default.
    pub browser: String,
    /// Detailed (DEBUG) lines from the app in the log, for troubleshooting; `LOG_LEVEL` overrides it.
    pub debug_log: bool,
    pub updates: UpdateSettings,
    pub view: ViewState,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            regions: vec!["Europe".to_owned()],
            event_keywords: Vec::new(),
            remind_days_before: 14,
            release_remind_days_before: 1,
            check_interval_hours: 24,
            registration_lead_minutes: 30,
            toast_enabled: true,
            alerts: AlertSettings::default(),
            email: EmailSettings::default(),
            telegram: TelegramSettings::default(),
            home: HomeLocation::default(),
            stores: StoreEventSettings::default(),
            start_at_logon: false,
            close_to_tray: false,
            theme: "gruvbox".to_owned(),
            language: String::new(),
            browser: String::new(),
            debug_log: false,
            updates: UpdateSettings::default(),
            view: ViewState::default(),
        }
    }
}

impl Settings {
    /// Whether tournaments in `region` are followed (any case; `*` follows all).
    pub fn follows_region(&self, region: &str) -> bool {
        let region = text::casefold(region);
        self.regions
            .iter()
            .map(|wanted| text::casefold(wanted))
            .any(|wanted| wanted == ALL_REGIONS || wanted == region)
    }

    /// Radius the store events are listed within: the Stores tab's, else the one in settings.
    pub fn store_radius_km(&self) -> i64 {
        self.view
            .stores
            .radius_km
            .filter(|radius| *radius != 0)
            .unwrap_or(self.stores.radius_km)
    }

    /// Radius TCG+ is searched within: the wider of the listed one and the one in settings, so alerts keep coming
    /// from the whole area in settings while the Stores tab is narrowed.
    pub fn store_search_radius_km(&self) -> i64 {
        self.store_radius_km().max(self.stores.radius_km)
    }

    /// Whether a tournament of this type in this region is worth an alert.
    pub fn alerts_for(&self, region: &str, tournament: &str) -> bool {
        self.follows_region(region)
            && self
                .alerts
                .tournament_types
                .iter()
                .any(|kind| kind == tournament)
    }

    /// Whether `text` names one of the event keywords (any case); with none set, everything matches.
    pub fn matches_keywords(&self, text: &str) -> bool {
        let keywords: Vec<String> = self
            .event_keywords
            .iter()
            .filter(|keyword| !text::strip(keyword).is_empty())
            .map(|keyword| text::casefold(keyword))
            .collect();
        let text = text::casefold(text);
        keywords.is_empty()
            || keywords
                .iter()
                .any(|keyword| text.contains(keyword.as_str()))
    }
}
