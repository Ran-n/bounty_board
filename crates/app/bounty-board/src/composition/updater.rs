/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:53:28.935206
+ Revised: 	2026/12/22 16:14:09.580493
*/

//! What finds and installs a new version, wired once for the use cases ([`super::build`]) and once on its own
//! ([`Updater::on`]): a start whose data a newer version wrote can build nothing else, and must still be updatable
//! (the in-app updater standard: "even if the user can't use the password, they can update").

use super::Adapters;
use crate::paths::DataFolder;
use bounty_board_core::clock::Clock;
use bounty_board_settings::{
    LoadProblem, Settings, SettingsLocked, SettingsRepository,
    repository::{FailureListener, Listener},
};
use bounty_board_update::{UpdateChecker, UpdateDownloader, UpdateInstall, UpdateInstaller};
use std::sync::Arc;

/// The checker of the release feeds and the install of what they offer, on nothing but the updates folder and the
/// adapters: the database and the settings file are never opened.
#[derive(Clone)]
pub struct Updater {
    pub checker: Arc<UpdateChecker>,
    pub installs: UpdateInstall,
}

impl Updater {
    /// The updater of the data in `folder`, on `adapters`. The settings are the defaults ([`Untouched`]): the offer
    /// reads neither the skipped version nor the automatic switch, and a settings file a newer version wrote may not
    /// be one this version can read, which opening it would move aside.
    pub fn on(folder: &DataFolder, adapters: Adapters) -> Self {
        let settings: Arc<dyn SettingsRepository> = Arc::new(Untouched::default());
        let checker = checker(&adapters, settings, adapters.clock.clone());
        let system = adapters.system;
        Self {
            checker,
            installs: installs(
                folder,
                system.downloader,
                system.installer,
                &adapters.version,
            ),
        }
    }
}

/// The checker of `adapters`' release feeds, which reads the skipped version and the automatic switch in `settings`.
pub(super) fn checker(
    adapters: &Adapters,
    settings: Arc<dyn SettingsRepository>,
    clock: Arc<dyn Clock>,
) -> Arc<UpdateChecker> {
    Arc::new(UpdateChecker::new(
        adapters.sources.releases.clone(),
        settings,
        &adapters.version,
        clock,
    ))
}

/// The install of new versions of `version`, prepared in `folder`'s updates folder.
pub(super) fn installs(
    folder: &DataFolder,
    downloader: Arc<dyn UpdateDownloader>,
    installer: Arc<dyn UpdateInstaller>,
    version: &str,
) -> UpdateInstall {
    UpdateInstall::new(downloader, installer, &folder.updates(), version)
}

/// The default settings, never read from or written to a file: changes are refused as for a locked file.
#[derive(Default)]
pub struct Untouched(Arc<Settings>);

impl SettingsRepository for Untouched {
    fn current(&self) -> Arc<Settings> {
        Arc::clone(&self.0)
    }

    fn load_problem(&self) -> Option<LoadProblem> {
        None
    }

    fn update(
        &self,
        _change: &mut dyn FnMut(&mut Settings),
    ) -> Result<Arc<Settings>, SettingsLocked> {
        Err(SettingsLocked)
    }

    fn subscribe(&self, _listener: Listener) {}

    fn subscribe_write_failed(&self, _listener: FailureListener) {}

    fn close(&self) {}
}
