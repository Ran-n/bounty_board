/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 16:10:54.957184
+ Revised: 	2026/12/22 20:18:00.276515
*/

//! The fakes the newer-data offer is tried on: a Yes/No box that answers as told, a progress that writes down what it
//! showed (and can have Cancel pressed), and an updater on fake feeds, downloads and installers.

use super::super::{Progress, Question, Shown};
use crate::composition::Updater;
use bounty_board_core::{SourceError, testing::FakeClock};
use bounty_board_settings::SettingsRepository;
use bounty_board_update::{
    Release, UpdateChecker, UpdateInstall,
    testing::{FakeReleaseFeed, FakeUpdateDownloader, FakeUpdateInstaller},
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// The version running in these tests.
pub const RUNNING: &str = "1.0.0";
/// The version the feeds name.
pub const OUT: &str = "1.2.0";

/// A box that answers as told and writes down what it was asked.
pub struct Answering {
    pub answer: Result<bool, String>,
    pub asked: Arc<Mutex<Vec<String>>>,
}

impl Answering {
    pub fn with(answer: Result<bool, String>) -> Self {
        Self {
            answer,
            asked: Arc::default(),
        }
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().expect("not poisoned").clone()
    }
}

impl Question for Answering {
    fn ask(&self, text: &str) -> Result<bool, String> {
        self.asked
            .lock()
            .expect("not poisoned")
            .push(text.to_owned());
        self.answer.clone()
    }
}

/// A progress that writes down each line it shows, and has Cancel pressed once `cancel_after` lines were shown.
#[derive(Default, Clone)]
pub struct Watching {
    pub lines: Arc<Mutex<Vec<(String, u64, u64)>>>,
    pub shown: Arc<Mutex<usize>>,
    pub cancel_after: Option<usize>,
    pub refuse: bool,
}

impl Watching {
    pub fn lines(&self) -> Vec<(String, u64, u64)> {
        self.lines.lock().expect("not poisoned").clone()
    }

    /// How many times it was shown.
    pub fn shown(&self) -> usize {
        *self.shown.lock().expect("not poisoned")
    }
}

impl Progress for Watching {
    fn show(&self, _title: &str) -> Result<Box<dyn Shown>, String> {
        if self.refuse {
            return Err("no shell here".to_owned());
        }
        *self.shown.lock().expect("not poisoned") += 1;
        Ok(Box::new(self.clone()))
    }
}

impl Shown for Watching {
    fn set(&self, text: &str, done: u64, total: u64) {
        let mut lines = self.lines.lock().expect("not poisoned");
        lines.push((text.to_owned(), done, total));
    }

    fn cancelled(&self) -> bool {
        self.cancel_after
            .is_some_and(|after| self.lines.lock().expect("not poisoned").len() >= after)
    }
}

/// An updater on fakes: the feeds, the download into `updates`, the release build in `app`.
pub struct Fakes {
    pub feed: Arc<FakeReleaseFeed>,
    pub downloader: Arc<FakeUpdateDownloader>,
    pub installer: Arc<FakeUpdateInstaller>,
    pub updater: Updater,
}

impl Fakes {
    /// The feeds answering `answer`, the skipped version and the switch in `settings`.
    pub fn new(
        answer: Result<Release, SourceError>,
        settings: Arc<dyn SettingsRepository>,
        app: Option<PathBuf>,
        updates: &Path,
    ) -> Self {
        let feed = Arc::new(FakeReleaseFeed::new(answer));
        let downloader = Arc::new(FakeUpdateDownloader::default());
        let installer = Arc::new(FakeUpdateInstaller::new(app));
        let checker = UpdateChecker::new(
            feed.clone(),
            settings,
            RUNNING,
            Arc::new(FakeClock::default()),
        );
        let installs = UpdateInstall::new(downloader.clone(), installer.clone(), updates, RUNNING);
        Self {
            feed,
            downloader,
            installer,
            updater: Updater {
                checker: Arc::new(checker),
                installs,
            },
        }
    }
}
