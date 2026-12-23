/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:51.331396
+ Revised: 	2026/12/22 12:14:01.500785
*/

//! The user's settings: every preference and its defaults, the remembered view state, how `settings.json` is read
//! and written (every 0.x format since 0.12), and the ports to the secret vault, the browsers and start at logon.

pub mod alert_settings;
pub mod browsers;
pub mod channels;
pub mod choices;
mod disk;
pub mod format;
pub mod home;
pub mod json_file;
mod lenient;
mod listeners;
pub mod placement;
pub mod ports;
pub mod preferences;
mod python_floats;
pub mod python_json;
pub mod repository;
mod settings_file;
pub mod startup;
pub mod view_state;
mod window_size;
pub mod writer;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use alert_settings::{AlertSettings, MAX_STORE_RADIUS_KM, StoreEventSettings};
pub use browsers::Browsers;
pub use channels::{EmailSettings, TelegramSettings};
pub use choices::{AlertSwitch, BrowserChoice};
pub use home::{HomeLocation, home_of};
pub use json_file::JsonSettingsRepository;
pub use placement::{Border, Fills, Frame, LEAST_HEIGHT, LEAST_WIDTH, is_on_screen};
pub use ports::{
    Autostart, BrowserCatalog, BrowserLaunchError, FolderOpener, InstalledBrowser, SecretVault,
    SecretVaultError,
};
pub use preferences::{ALL_REGIONS, KNOWN_REGIONS, Settings, UpdateSettings};
pub use repository::{FailureListener, Listener, LoadProblem, SettingsLocked, SettingsRepository};
pub use startup::{StartAtLogon, StartAtLogonError, Switch};
pub use view_state::{ViewState, WindowSize};
pub use writer::{SaveError, SettingsWriter};
