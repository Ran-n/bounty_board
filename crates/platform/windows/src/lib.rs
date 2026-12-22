/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.463188
+ Revised: 	2026/12/22 20:18:05.200065
*/

//! Windows itself (`adapters/windows/*`, `adapters/system_locale.py`, `adapters/app_version.py`): the tray icon
//! (`tray-icon`), start at logon, the installed browsers, launching the app again, how it was installed and
//! packaged, the system language, installing an update (the one-file swap of this app, and the 0.x helper's
//! folder swap the bridge zip still performs), and the progress dialog of an update downloaded before the window.
//!
//! Everything that touches the registry goes through [`registry::Registry`], and everything that starts a
//! process through [`process::Spawner`], so the tests run on fakes or on a scratch registry key and never change
//! the user's own settings.

pub mod autostart;
pub mod browsers;
pub mod credential_calls;
pub mod folders;
pub mod icon;
pub mod installed;
pub mod os_version;
pub mod packaged;
pub mod process;
pub mod progress;
pub mod registry;
pub mod scratch_pc;
pub mod self_launch;
pub mod system_locale;
pub mod tray;
pub mod update;

#[cfg(test)]
mod tests;

pub use autostart::RegistryAutostart;
pub use browsers::RegistryBrowsers;
pub use folders::ExplorerFolders;
#[cfg(windows)]
pub use installed::RunningMark;
pub use installed::{record_version, refresh_record};
pub use os_version::windows_version;
pub use packaged::{Packaged, app_version, started_minimized, updated_from, waits_for};
pub use progress::ProgressWindow;
pub use registry::{Hive, RegKey, Registry};
pub use scratch_pc::ScratchPc;
pub use tray::{TrayIcon, TrayMenu};
pub use update::WindowsUpdateInstaller;
