/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:47.698310
+ Revised: 	2026/12/27 12:27:42.816310
*/

//! Whether a new version of the app is out (`application/updates.py`'s `UpdateChecker`): asked of the release
//! feeds at every start and every hour while the app runs, by [`UpdateWatch`](crate::watch::UpdateWatch) (while the
//! Check for new versions switch is on), and whenever the user presses Check now. A check that settled nothing (it
//! failed, or found a release still going up) comes due again after [`UPDATE_RETRY_AFTER`] (the in-app updater
//! standard). The times are kept in memory only, because every start checks, however recent the last one was.
//!
//! What is offered follows the skipped version live: Skip this version hides the offer at once, without a new
//! check, and it stays hidden until a newer release comes out.

use crate::{
    ports::ReleaseFeed,
    release::{Release, ReleaseState, release_state},
    version::{Version, version_or_none},
};
use bounty_board_core::{Clock, SourceError};
use bounty_board_settings::SettingsRepository;
use jiff::{SignedDuration, Timestamp};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

const TARGET: &str = "bounty_board::update";

/// How long after an answer the automatic check runs again, while the app stays open.
pub const UPDATE_CHECK_EVERY: SignedDuration = SignedDuration::from_hours(1);
/// How long after a check that failed, or found a release without its build yet, the automatic check tries again.
pub const UPDATE_RETRY_AFTER: SignedDuration = SignedDuration::from_mins(15);

/// What the last check found.
#[derive(Debug, Clone, Default)]
pub struct UpdateStatus {
    /// The release to tell the user about: newer than the running one and than the skipped one.
    pub offered: Option<Release>,
    /// The latest release the feeds named; kept when a later check fails.
    pub latest: Option<Release>,
    /// When the feeds were last asked (whatever they answered); `None` before the first time.
    pub checked_at: Option<Timestamp>,
    /// Why the last check failed (the UI words it with `failure_text`); `None` when it worked.
    pub error: Option<SourceError>,
    /// The latest release is newer than the running one (offered, or skipped).
    pub newer: bool,
    /// A check is running now.
    pub checking: bool,
    /// The latest release is newer, but has no signed build to install (binary, `.b3` or signature missing).
    pub no_build: Option<Release>,
}

impl UpdateStatus {
    /// The latest release is newer than the running one, but the user skipped it.
    pub fn skipped(&self) -> bool {
        self.newer && self.offered.is_none() && self.no_build.is_none()
    }
}

#[derive(Default)]
struct Known {
    latest: Option<Release>,
    checked_at: Option<Timestamp>,
    /// The last check ended with an answer that needs no second look soon.
    settled: bool,
    error: Option<SourceError>,
    checking: bool,
    announced: HashSet<Version>,
}

/// Asks the feeds for the latest release and keeps what they said.
pub struct UpdateChecker {
    feed: Arc<dyn ReleaseFeed>,
    settings: Arc<dyn SettingsRepository>,
    current_version: String,
    current: Option<Version>,
    clock: Arc<dyn Clock>,
    /// One check at a time: the watch's, a Check now and the one that keeps this version's own setup can overlap.
    checking: Mutex<()>,
    known: Mutex<Known>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl UpdateChecker {
    /// `current_version` is the running app's (one that isn't a plain `x.y.z`, `unknown` or a development
    /// build's `1.0.0-dev.0`, counts as unknown: then any release is newer).
    pub fn new(
        feed: Arc<dyn ReleaseFeed>,
        settings: Arc<dyn SettingsRepository>,
        current_version: &str,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            feed,
            settings,
            current_version: current_version.to_owned(),
            current: version_or_none(current_version),
            clock,
            checking: Mutex::new(()),
            known: Mutex::new(Known::default()),
        }
    }

    pub fn current_version(&self) -> &str {
        &self.current_version
    }

    /// What is known now, with the skipped version as the settings hold it now.
    pub fn status(&self) -> UpdateStatus {
        let known = locked(&self.known);
        let skipped = self.settings.current().updates.skipped.clone();
        let latest = known.latest.clone();
        let state = latest
            .as_ref()
            .map(|latest| release_state(self.current.as_ref(), latest, &skipped));
        let pick = |wanted| latest.clone().filter(|_| state == Some(wanted));
        UpdateStatus {
            offered: pick(ReleaseState::Available),
            no_build: pick(ReleaseState::NoBuild),
            newer: latest.as_ref().is_some_and(|latest| self.is_newer(latest)),
            latest,
            checked_at: known.checked_at,
            error: known.error.clone(),
            checking: known.checking,
        }
    }

    fn is_newer(&self, release: &Release) -> bool {
        self.current
            .as_ref()
            .is_none_or(|current| release.version > *current)
    }

    /// Whether the automatic check should run: the switch is on, and there was no check yet, or the wait after the
    /// last one is over ([`UPDATE_CHECK_EVERY`], or [`UPDATE_RETRY_AFTER`] when it settled nothing).
    pub fn due(&self, now: Timestamp) -> bool {
        if !self.settings.current().updates.check {
            return false;
        }
        let known = locked(&self.known);
        let wait = if known.settled {
            UPDATE_CHECK_EVERY
        } else {
            UPDATE_RETRY_AFTER
        };
        // A last time in the future is from before the PC's clock was put back.
        known
            .checked_at
            .is_none_or(|last| now < last || now.duration_since(last) >= wait)
    }

    /// The automatic check, when it is due; whether it was made.
    pub fn check_if_due(&self) -> bool {
        let due = self.due(self.clock.now());
        if due {
            self.check();
        }
        due
    }

    /// Asks the feeds now; a failure is logged and kept in [`UpdateStatus::error`], never returned.
    pub fn check(&self) -> UpdateStatus {
        let _one_at_a_time = locked(&self.checking);
        let asking = Asking::start(self);
        let answer = self.feed.latest();
        let mut known = locked(&self.known);
        match answer {
            Ok(latest) => {
                self.announce(&latest, &mut known.announced);
                known.settled = !self.is_newer(&latest) || latest.installable();
                known.latest = Some(latest);
                known.error = None;
            }
            Err(error) => {
                tracing::warn!(target: TARGET, "checking for a new version failed: {error}");
                known.error = Some(error);
            }
        }
        drop(known);
        drop(asking);
        self.status()
    }

    fn announce(&self, latest: &Release, announced: &mut HashSet<Version>) {
        let running = &self.current_version;
        if !self.is_newer(latest) {
            tracing::debug!(target: TARGET, "latest release {}; running {running}: up to date", latest.version);
        } else if announced.insert(latest.version.clone()) {
            tracing::info!(target: TARGET, "version {} is out (running {running})", latest.version);
            if !latest.installable() {
                tracing::info!(target: TARGET, "release {} has no signed build yet: not offered", latest.version);
            }
        }
    }
}

/// A check under way: shown as checking until it ends, which records when it was asked, however it ends.
struct Asking<'a>(&'a UpdateChecker);

impl<'a> Asking<'a> {
    fn start(checker: &'a UpdateChecker) -> Self {
        let mut known = locked(&checker.known);
        known.checking = true;
        known.settled = false; // until it says otherwise: a bug in it settles nothing
        drop(known);
        Self(checker)
    }
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        let now = self.0.clock.now();
        let mut known = locked(&self.0.known);
        known.checked_at = Some(now);
        known.checking = false;
    }
}
