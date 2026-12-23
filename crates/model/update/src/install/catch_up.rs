/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:24:34.654836
+ Revised: 	2026/12/23 17:35:10.414217
*/

//! Catching up an installed copy that an older updater swapped (1.0.0's replaces only the program): this version's own
//! setup is run once, so the copy ends as a fresh install leaves it.
//!
//! It takes two starts. The first downloads and proves the setup behind the window ([`UpdateInstall::keep_own_setup`]);
//! the next runs it before any window opens ([`UpdateInstall::catch_up`]), so nothing the user is doing is cut off. The
//! version tried is written down before the setup runs: one that fails isn't run again at every start.

use super::{InstallPhase, TARGET, UpdateInstall};
use crate::{
    names::{Build, SETUP_KEPT},
    ports::{Reopen, Watch},
    release::Release,
};
use std::{io, path::PathBuf};

/// Names the version whose own setup was run last, in the updates folder.
pub const CAUGHT_UP_FILE: &str = "caught-up.txt";

impl UpdateInstall {
    /// Whether this is an installed copy whose setup never ran for the running version, and wasn't tried yet.
    pub fn behind_its_setup(&self) -> bool {
        self.supported()
            && self.0.installer.build() == Build::Setup
            && self.0.installer.swapped(&self.0.current_version)
            && !self.tried()
    }

    fn tried(&self) -> bool {
        match std::fs::read_to_string(self.0.dir.join(CAUGHT_UP_FILE)) {
            Ok(version) => version.trim() == self.0.current_version,
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => {
                tracing::warn!(target: TARGET, "could not read which setup was tried, so none is run: {error}");
                true
            }
        }
    }

    fn own_setup(&self) -> PathBuf {
        self.0.dir.join(&self.0.current_version).join(SETUP_KEPT)
    }

    /// Downloads and proves the running version's own setup when this copy is behind it, for the next start to run;
    /// whether it is kept now. Only when `latest`, what the feeds named, is this very version: a newer one updates the
    /// copy through its setup anyway.
    pub fn keep_own_setup(&self, latest: &Release) -> bool {
        if !self.behind_its_setup()
            || self.0.current.as_ref() != Some(&latest.version)
            || !latest.installable()
        {
            return false;
        }
        if self.own_setup().is_file() {
            return true;
        }
        let folder = self.0.dir.join(&self.0.current_version);
        let mut quiet = |_, _| {};
        let watch = Watch {
            progress: &mut quiet,
            stop: &self.0.stop,
        };
        match self.0.downloader.download(latest, &folder, watch) {
            Ok(_) => {
                tracing::info!(target: TARGET, "an older updater swapped this copy: its own setup is ready to run at the next start");
                true
            }
            Err(error) => {
                tracing::warn!(target: TARGET, "this version's own setup could not be downloaded (tried again at the next start): {error}");
                false
            }
        }
    }

    /// Runs the setup an earlier start kept, once: `true` when it started and this run must end for it. It opens the app
    /// again as `reopen` says. A newer version prepared meanwhile goes first, and nothing is run.
    pub fn catch_up(&self, reopen: Reopen) -> bool {
        let (setup, version) = (self.own_setup(), &self.0.current_version);
        if self.state().phase != InstallPhase::Idle
            || !setup.is_file()
            || !self.behind_its_setup()
            || self.proves(version, &setup).is_err()
        {
            return false;
        }
        if let Err(error) = std::fs::write(self.0.dir.join(CAUGHT_UP_FILE), version) {
            tracing::warn!(target: TARGET, "could not write down that this version's setup is run, so it isn't: {error}");
            return false;
        }
        match self.0.installer.catch_up(&setup, version, reopen) {
            Ok(()) => {
                tracing::info!(target: TARGET, "running this version's own setup once, as an older updater swapped only the program");
                true
            }
            Err(error) => {
                tracing::warn!(target: TARGET, "this version's own setup could not be run: {error}");
                false
            }
        }
    }
}
