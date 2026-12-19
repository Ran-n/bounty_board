/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.735030
+ Revised: 	2026/12/15 13:30:40.295752
*/

//! [`SettingsRepository`] kept as `settings.json` in the app's data folder, with std file IO only.
//!
//! A change is applied in memory at once and written by one background thread ([`SettingsWriter`]). Writes are
//! atomic (temp file + replace); a replace that Windows refuses because another program has the file open at
//! that instant is retried briefly. An unreadable file is moved aside to `settings.json.bad` and defaults are
//! used; [`SettingsRepository::load_problem`] tells the window so it can say so instead of silently resetting. A
//! file that stays locked at start-up is left alone: defaults are used and nothing is saved over it this run.

use crate::disk::StdDisk;
use crate::format;
use crate::listeners::Audience;
use crate::preferences::Settings;
use crate::repository::{
    FailureListener, Listener, LoadProblem, SettingsLocked, SettingsRepository,
};
use crate::settings_file::{REPLACE_PAUSE, SettingsFile};
use crate::writer::{CLOSE_TIMEOUT, SaveError, SettingsWriter};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The settings kept in `settings.json`.
pub struct JsonSettingsRepository {
    current: Mutex<Arc<Settings>>,
    /// Held through a change, so changes from several threads apply one after another; `current` is locked only
    /// to read or swap it, so a change (or a listener) may read the settings.
    updating: Mutex<()>,
    listeners: Audience<Settings>,
    failure_listeners: Arc<Audience<SaveError>>,
    writer: SettingsWriter,
    problem: Option<LoadProblem>,
}

impl JsonSettingsRepository {
    /// The settings in the file at `path` (defaults when there is none yet, or it can't be read).
    pub fn open(path: impl Into<PathBuf>) -> Self {
        Self::open_on(SettingsFile {
            path: path.into(),
            disk: Arc::new(StdDisk::REAL),
            pause: REPLACE_PAUSE,
            newline: format::NEWLINE,
        })
    }

    pub(crate) fn open_on(file: SettingsFile) -> Self {
        let (settings, problem) = file.load();
        let failure_listeners = Arc::new(Audience::new("a settings write-failure listener"));
        let told = Arc::clone(&failure_listeners);
        let writer = SettingsWriter::new(
            Box::new(move |settings| file.write(settings)),
            Box::new(move |error| told.tell(error)),
        );
        Self {
            current: Mutex::new(Arc::new(settings)),
            updating: Mutex::new(()),
            listeners: Audience::new("a settings listener"),
            failure_listeners,
            writer,
            problem,
        }
    }

    /// Waits until every change made so far is on disk (or `timeout` passes); whether it was.
    pub fn flush(&self, timeout: Duration) -> bool {
        self.writer.flush(timeout)
    }
}

impl SettingsRepository for JsonSettingsRepository {
    fn current(&self) -> Arc<Settings> {
        Arc::clone(&locked(&self.current))
    }

    fn load_problem(&self) -> Option<LoadProblem> {
        self.problem.clone()
    }

    fn update(
        &self,
        change: &mut dyn FnMut(&mut Settings),
    ) -> Result<Arc<Settings>, SettingsLocked> {
        if self.problem == Some(LoadProblem::Locked) {
            return Err(SettingsLocked);
        }
        let updated = {
            let _one_at_a_time = locked(&self.updating);
            let mut updated = format::copied(&self.current());
            change(&mut updated);
            let updated = Arc::new(updated);
            *locked(&self.current) = Arc::clone(&updated);
            self.writer.submit(Arc::clone(&updated));
            updated
        };
        // The change is made; one failing listener must not hide it or starve the rest.
        self.listeners.tell(&updated);
        Ok(updated)
    }

    fn subscribe(&self, listener: Listener) {
        self.listeners.add(listener);
    }

    fn subscribe_write_failed(&self, listener: FailureListener) {
        self.failure_listeners.add(listener);
    }

    fn close(&self) {
        self.writer.close(CLOSE_TIMEOUT);
    }
}
