/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:06.994622
+ Revised: 	2026/12/23 15:00:13.669302
*/

//! Save diagnostics: one zip to attach to a problem report, holding the log files as they are, `about.txt` (the
//! run header, a few settings and how much data the app holds, as counts) and `settings.json` with personal
//! values masked. The database is left out (it holds players' names, emails, phones and dates of birth), and
//! secrets live in the OS credential store, never in a file read here.

use bounty_board_core::clock::utc_now;
use bounty_board_core::store::{Stats, StoreError, UnitOfWorkFactory};
use bounty_board_settings::python_json::python_json;
use bounty_board_settings::{Settings, SettingsRepository};
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde_json::Value;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zip::result::DateTimeRangeError;
use zip::write::SimpleFileOptions;

const TARGET: &str = "bounty_board::diagnostics";

/// Settings that say who or where the user is: shown only as [`SET`] or [`EMPTY`].
pub const MASKED: [&str; 16] = [
    "email.sender",
    "email.recipient",
    "telegram.chat_id",
    "home.label",
    "home.latitude",
    "home.longitude",
    "view.map.center_latitude", // the map is usually left centred near home
    "view.map.center_longitude",
    "stores.favourite_stores", // the shops near home, and the events in them
    "view.stores.open_store",
    "view.stores.open_details",
    "view.stores.more_details",
    "view.stores.history_open",
    "view.stores.query",
    "view.map.selected_store",
    "view.map.shared_stores",
];
pub const SET: &str = "<set>";
pub const EMPTY: &str = "<empty>";
pub const LOGS_FOLDER: &str = "logs";
pub const ABOUT: &str = "about.txt";
pub const SETTINGS: &str = "settings.json";

/// The zip written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticsResult {
    pub target: PathBuf,
    /// Files in the zip.
    pub files: usize,
    /// The zip's size in bytes.
    pub size: u64,
    /// Log files that couldn't be read (each also noted in `about.txt`).
    pub skipped: Vec<String>,
}

/// The zip could not be written.
#[derive(Debug, thiserror::Error)]
pub enum DiagnosticsError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Store(#[from] StoreError),
    /// A [`MASKED`] setting isn't in the settings (renamed?): its value would go out as it is, so nothing does.
    #[error("no setting {0} to mask: the settings were not written")]
    NotMasked(&'static str),
}

/// The settings as saved, with every [`MASKED`] value replaced by [`SET`] or [`EMPTY`].
pub fn masked_settings(settings: &Settings) -> Result<Value, DiagnosticsError> {
    let mut data = bounty_board_settings::format::to_value(settings);
    mask(&mut data)?;
    Ok(data)
}

/// Masks every [`MASKED`] value of `data`; an error when one isn't there.
pub(crate) fn mask(data: &mut Value) -> Result<(), DiagnosticsError> {
    for path in MASKED {
        let mut parts = path.split('.');
        let value = parts.try_fold(&mut *data, |at, part| at.get_mut(part));
        let value = value.ok_or(DiagnosticsError::NotMasked(path))?;
        let empty = match &*value {
            Value::Null => true,
            Value::String(text) => text.is_empty(),
            Value::Array(items) => items.is_empty(),
            _ => false,
        };
        *value = Value::from(if empty { EMPTY } else { SET });
    }
    Ok(())
}

/// `now` as a zip dates its files: to two seconds, from 1980 to 2107.
pub(crate) fn zip_date(now: DateTime) -> Result<zip::DateTime, DateTimeRangeError> {
    let [month, day] = [now.month(), now.day()].map(i8::unsigned_abs);
    let [hour, minute, second] = [now.hour(), now.minute(), now.second()].map(i8::unsigned_abs);
    let year = u16::try_from(now.year())?;
    zip::DateTime::from_date_and_time(year, month, day, hour, minute, second)
}

/// Writes `files` to a zip at `target`; one that fails part-way is deleted, so no broken zip is attached to a report.
fn write_zip(target: &Path, files: &[(String, Vec<u8>)]) -> Result<(), DiagnosticsError> {
    let file = fs::File::create(target)?;
    fill_zip(file, files).inspect_err(|_| {
        if let Err(error) = fs::remove_file(target) {
            tracing::warn!(target: TARGET, "could not delete the unfinished {}: {error}", target.display());
        }
    })
}

/// Dated now in the user's time zone, as Python's `writestr` dates them.
fn fill_zip(file: fs::File, files: &[(String, Vec<u8>)]) -> Result<(), DiagnosticsError> {
    let now = TimeZone::system().to_datetime(utc_now());
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip_date(now).map_err(zip::result::ZipError::from)?);
    let mut archive = zip::ZipWriter::new(file);
    for (name, data) in files {
        archive.start_file(name.as_str(), options)?;
        archive.write_all(data)?;
    }
    archive.finish()?;
    Ok(())
}

/// The run header's lines, as the log starts each run.
pub type Header = Arc<dyn Fn() -> Vec<String> + Send + Sync>;

/// Writes the diagnostics zip.
pub struct Diagnostics<F> {
    settings: Arc<dyn SettingsRepository>,
    uow: F,
    log_dir: PathBuf,
    header: Header,
}

/// A log file read, or why it couldn't be.
type Logs = (Vec<(String, Vec<u8>)>, Vec<(String, String)>);

impl<F> Diagnostics<F>
where
    F: UnitOfWorkFactory,
    F::Work: Stats,
{
    pub fn new(
        settings: Arc<dyn SettingsRepository>,
        uow: F,
        log_dir: PathBuf,
        header: Header,
    ) -> Self {
        Self {
            settings,
            uow,
            log_dir,
            header,
        }
    }

    /// Writes the zip to `target`; an error when it can't be written.
    pub fn build(&self, target: &Path) -> Result<DiagnosticsResult, DiagnosticsError> {
        let (logs, skipped) = self.read_logs()?;
        let current = self.settings.current();
        let about = self.about(&current, &skipped)?;
        let settings = python_json(&masked_settings(&current)?);
        let logs = logs.into_iter();
        let mut files: Vec<(String, Vec<u8>)> = logs
            .map(|(name, data)| (format!("{LOGS_FOLDER}/{name}"), data))
            .collect();
        files.push((ABOUT.to_owned(), about.into_bytes()));
        files.push((SETTINGS.to_owned(), settings.into_bytes()));
        write_zip(target, &files)?;
        let result = DiagnosticsResult {
            target: target.to_owned(),
            files: files.len(),
            size: fs::metadata(target)?.len(),
            skipped: skipped.into_iter().map(|(name, _)| name).collect(),
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "a zip's size in KB, rounded for the log"
        )]
        let kilobytes = ((result.size as f64 / 1024.0).round_ties_even() as u64).max(1);
        tracing::info!(
            target: TARGET,
            "diagnostics saved to {} ({} files, {kilobytes} KB)",
            target.display(),
            result.files
        );
        Ok(result)
    }

    /// Every file in the logs folder, read whole now; one that can't be read is skipped, not fatal.
    fn read_logs(&self) -> io::Result<Logs> {
        let (mut read, mut skipped) = (Vec::new(), Vec::new());
        if !self.log_dir.is_dir() {
            return Ok((read, skipped));
        }
        let mut files: Vec<(String, PathBuf)> = fs::read_dir(&self.log_dir)?
            .map(|entry| entry.map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())))
            .collect::<io::Result<_>>()?;
        files.retain(|(_, path)| path.is_file());
        // as Windows orders names, whatever their case
        files.sort_by_cached_key(|(name, _)| (name.to_lowercase(), name.clone()));
        for (name, path) in files {
            match fs::read(&path) {
                Ok(data) => read.push((name, data)),
                Err(error) => {
                    tracing::warn!(target: TARGET, "diagnostics: {name} could not be read ({error}); left out");
                    skipped.push((name, error.to_string()));
                }
            }
        }
        Ok((read, skipped))
    }

    fn about(
        &self,
        settings: &Settings,
        skipped: &[(String, String)],
    ) -> Result<String, StoreError> {
        let counts = self.uow.begin()?.stats().counts()?;
        let language = if settings.language.is_empty() {
            "system"
        } else {
            &settings.language
        };
        let mut lines = (self.header)();
        lines.extend([
            String::new(),
            format!("theme {}", settings.theme),
            format!("language {language}"),
            format!(
                "debug_log {}",
                if settings.debug_log { "True" } else { "False" }
            ),
            String::new(),
            format!("tournaments {}", counts.tournaments),
            format!("store events {}", counts.store_events),
            format!("products {}", counts.products),
            format!("players {}", counts.players),
            format!("unread alerts {}", counts.unread_alerts),
        ]);
        if !skipped.is_empty() {
            lines.push(String::new());
            lines.extend(
                skipped
                    .iter()
                    .map(|(name, error)| format!("{name}: could not be read ({error})")),
            );
        }
        Ok(lines.join("\n") + "\n")
    }
}
