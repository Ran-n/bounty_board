/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:55.220168
+ Revised: 	2026/12/22 16:08:17.681927
*/

//! The model under test: in memory, held back or broken as a test needs.

mod model;

use crate::{Folders, Quit, Services};
use bounty_board_core::{Clock, SourceError, testing::FakeClock};
use bounty_board_licence::{Licence, testing::LicenceWorld};
use bounty_board_settings::{
    Browsers, InstalledBrowser, LoadProblem, Settings, SettingsRepository, StartAtLogon,
    testing::{FakeAutostart, FakeBrowserCatalog, FakeFolders, FakeSettings},
};
use bounty_board_update::{
    Release, ReleaseFeed, UpdateChecker, UpdateInstall,
    testing::{FakeReleaseFeed, FakeUpdateDownloader, FakeUpdateInstaller, release},
};
pub use model::{Answers, FakeModel, LONGEST};
use std::{
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

pub fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Everything the tab is wired to, and what a test looks at of it.
pub struct World {
    pub model: Arc<FakeModel>,
    pub settings: Arc<FakeSettings>,
    pub catalog: Arc<FakeBrowserCatalog>,
    pub autostart: Arc<FakeAutostart>,
    pub opener: Arc<FakeFolders>,
    pub clock: FakeClock,
    pub licences: LicenceWorld,
    pub licence: Arc<Licence>,
    pub feed: Arc<FakeReleaseFeed>,
    pub updates: Arc<UpdateChecker>,
    pub downloader: Arc<FakeUpdateDownloader>,
    pub installer: Arc<FakeUpdateInstaller>,
    pub installs: UpdateInstall,
    /// Where the new versions are prepared, deleted with the world.
    pub scratch: tempfile::TempDir,
    pub log_level: Option<String>,
}

pub const RUNNING: &str = "0.16.1";
pub const NEW: &str = "99.0.0";

/// Where the app's folders are said to be: what the UI tests show is never a folder of this PC.
pub fn folders() -> Folders {
    let data = PathBuf::from(r"C:\Bounty Board\data");
    Folders {
        logs: data.join("logs"),
        data,
    }
}

impl World {
    /// A release build's settings, before any check for a new version.
    pub fn new() -> Self {
        Self::made().packaged()
    }

    fn made() -> Self {
        let settings = Arc::new(FakeSettings::default());
        let licences = LicenceWorld::new();
        let clock = licences.clock.clone();
        let feed = Arc::new(FakeReleaseFeed::answering(release(NEW)));
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let downloader = Arc::new(FakeUpdateDownloader::default());
        let installer = Arc::new(FakeUpdateInstaller::new(None));
        let time = Arc::new(clock.clone());
        let updates = UpdateChecker::new(feed.clone(), settings.clone(), RUNNING, time);
        let prepared = scratch.path().join("updates");
        let installs =
            UpdateInstall::new(downloader.clone(), installer.clone(), &prepared, RUNNING);
        Self {
            model: Arc::new(FakeModel::new(settings.clone())),
            catalog: Arc::default(),
            autostart: Arc::default(),
            opener: Arc::default(),
            licence: Arc::new(licences.licence()),
            updates: Arc::new(updates),
            log_level: None,
            settings,
            clock,
            licences,
            feed,
            downloader,
            installer,
            installs,
            scratch,
        }
    }

    /// The app runs from a folder of its own, so a new version can be installed: a release build, as [`new`](Self::new)
    /// makes it.
    pub fn packaged(self) -> Self {
        let app = self.scratch.path().join("Bounty Board");
        std::fs::create_dir_all(&app).expect("the app's folder");
        *locked(&self.installer.app) = Some(app);
        self
    }

    /// A build from source: no folder of its own to put a new version in.
    pub fn built_from_source(self) -> Self {
        *locked(&self.installer.app) = None;
        self
    }

    /// A check for a new version ends in a bug.
    pub fn break_the_feed(&mut self) {
        struct Broken;
        impl ReleaseFeed for Broken {
            fn name(&self) -> &'static str {
                "GitHub"
            }

            fn latest(&self) -> Result<Release, SourceError> {
                panic!("boom")
            }
        }
        let clock = Arc::new(self.clock.clone());
        let updates = UpdateChecker::new(Arc::new(Broken), self.settings.clone(), RUNNING, clock);
        self.updates = Arc::new(updates);
    }

    /// No change of the settings is saved from now on, as when their file was locked at start-up.
    pub fn refuse_saves(&self) {
        *locked(&self.settings.problem) = Some(LoadProblem::Locked);
    }

    pub fn install_browsers(&self) {
        let browser = |key: &str, name: &str| InstalledBrowser {
            key: key.to_owned(),
            name: name.to_owned(),
            executable: PathBuf::from(format!("C:/{name}/{name}.exe")),
        };
        *locked(&self.catalog.browsers) =
            vec![browser("FIREFOX.EXE", "Firefox"), browser("Brave", "Brave")];
    }

    pub fn change(&self, change: impl Fn(&mut Settings)) {
        let changed = self.settings.update(&mut |settings| change(settings));
        changed.expect("settings that can be changed");
    }

    /// A home already set.
    pub fn at_home(self) -> Self {
        self.change(|settings| {
            "Vigo, Spain".clone_into(&mut settings.home.label);
            settings.home.latitude = Some(42.24);
            settings.home.longitude = Some(-8.72);
        });
        self
    }

    pub fn current(&self) -> Arc<Settings> {
        self.settings.current()
    }

    pub fn services(&self) -> Services {
        let settings: Arc<dyn SettingsRepository> = self.settings.clone();
        let clock: Arc<dyn Clock> = Arc::new(self.clock.clone());
        Services {
            data: self.model.clone(),
            browsers: Arc::new(Browsers::new(self.catalog.clone(), settings.clone())),
            start_at_logon: Arc::new(StartAtLogon::new(self.autostart.clone(), settings.clone())),
            licence: Arc::clone(&self.licence),
            opener: self.opener.clone(),
            folders: folders(),
            log_level: self.log_level.clone(),
            settings,
            clock,
        }
    }
}

/// Quitting, which only writes down that it was asked.
pub fn quits(world: &World) -> Quit {
    let order = Arc::clone(&world.installer.order);
    Rc::new(move |_| {
        locked(&order).push("quit");
        true
    })
}
