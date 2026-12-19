/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.223610
+ Revised: 	2026/12/15 13:30:40.265182
*/

//! The settings file itself: read (a busy file tried again, an unreadable one moved aside) and written (to a temp
//! file on the disk first, then swapped in, a busy file tried again).

use crate::disk::Disk;
use crate::format;
use crate::preferences::Settings;
use crate::repository::LoadProblem;
use crate::writer::{SaveError, TARGET};
use bounty_board_core::failures::is_permission_error;
use std::{fmt::Display, io, path::PathBuf, sync::Arc, thread, time::Duration};

/// Tries at writing (or reading) a file another program holds open.
pub const REPLACE_ATTEMPTS: u32 = 5;
/// The pause before the first retry (then twice, three times… as long): an antivirus scan, the search indexer
/// or an editor reading the file holds it for a moment, and Windows refuses to replace an open file.
pub const REPLACE_PAUSE: Duration = Duration::from_millis(50);

/// The settings file: where it is, the disk it is on, and the pause between tries at a busy file.
pub(crate) struct SettingsFile {
    pub path: PathBuf,
    pub disk: Arc<dyn Disk>,
    pub pause: Duration,
    /// Ends each line of the file ([`format::NEWLINE`]: as the Python app wrote it on this system).
    pub newline: &'static str,
}

impl SettingsFile {
    pub(crate) fn load(&self) -> (Settings, Option<LoadProblem>) {
        let path = self.path.display();
        if !self.disk.exists(&self.path) {
            tracing::info!(target: TARGET, "no settings file yet, using defaults");
            return (Settings::default(), None);
        }
        match self.read() {
            // Busy, not broken (Windows also refuses to read a folder this way).
            Err(error) if is_permission_error(&error) && !self.disk.is_dir(&self.path) => {
                tracing::error!(
                    target: TARGET,
                    "settings file {path} is locked ({error}); using defaults and saving nothing this run"
                );
                (Settings::default(), Some(LoadProblem::Locked))
            }
            Err(error) => self.set_aside(&error),
            Ok(bytes) => match format::from_bytes(&bytes) {
                Ok(settings) => (settings, None),
                Err(error) => self.set_aside(&error),
            },
        }
    }

    /// The file's bytes. A sharing violation (an antivirus scan, an editor) is tried again briefly, then returned
    /// with the file left where it is: it is not unreadable, only busy.
    fn read(&self) -> io::Result<Vec<u8>> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            match self.disk.read(&self.path) {
                Err(error) if is_permission_error(&error) && attempt < REPLACE_ATTEMPTS => {
                    let path = self.path.display();
                    tracing::warn!(target: TARGET, "settings file {path} is in use ({error}); trying again");
                    thread::sleep(self.pause * attempt);
                }
                read => return read,
            }
        }
    }

    /// Moves the unreadable file aside (or notes that it couldn't be) and starts on defaults.
    fn set_aside(&self, cause: &dyn Display) -> (Settings, Option<LoadProblem>) {
        let backup = self.backup_path();
        let (path, moved_to) = (self.path.display(), backup.display());
        tracing::error!(
            target: TARGET,
            "settings file {path} is unreadable ({cause}); moved to {moved_to}, using defaults"
        );
        if let Err(error) = self.disk.replace(&self.path, &backup) {
            // Locked or read-only: start on defaults rather than not at all.
            tracing::error!(
                target: TARGET,
                "settings file {path} could not be moved to {moved_to} ({error}); using defaults"
            );
            return (Settings::default(), Some(LoadProblem::Unmoved));
        }
        let name = backup
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let problem = LoadProblem::Reset {
            backup: name.unwrap_or_default(),
        };
        (Settings::default(), Some(problem))
    }

    /// `settings.json.bad`, or a timestamped name when an earlier bad file is still there (it may be the only copy
    /// of the user's settings).
    fn backup_path(&self) -> PathBuf {
        let backup = self.path.with_extension("json.bad");
        if !self.disk.exists(&backup) {
            return backup;
        }
        let stamp = jiff::ZonedDateTime::now().strftime("%Y%m%d-%H%M%S-%6f");
        self.path.with_extension(format!("{stamp}.json.bad"))
    }

    /// Writes the settings: to a temp file on the disk first, then in the file's place.
    pub(crate) fn write(&self, settings: &Settings) -> Result<(), SaveError> {
        let temp = self.path.with_extension("json.tmp");
        self.disk.write_synced(
            &temp,
            format::to_file_text(settings, self.newline).as_bytes(),
        )?;
        let mut attempt = 0;
        loop {
            attempt += 1;
            let Err(error) = self.disk.replace(&temp, &self.path) else {
                return Ok(());
            };
            let path = self.path.display();
            if !is_permission_error(&error) {
                return Err(error.into());
            }
            if attempt == REPLACE_ATTEMPTS {
                tracing::error!(
                    target: TARGET,
                    "settings file {path} stayed locked through {attempt} attempts: {error}"
                );
                return Err(error.into());
            }
            // Someone has the file open this instant: Windows refuses the swap.
            tracing::warn!(target: TARGET, "settings file {path} is in use ({error}); trying again");
            thread::sleep(self.pause * attempt);
        }
    }
}
