/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.135229
+ Revised: 	2026/12/21 14:48:09.108532
*/

//! Logging as the Python app does it (`bootstrap/logging_setup.py`), so the log folder reads the same after
//! the update: the console and two rotating files in `<data>/logs`, `bounty_board.log` (everything) and
//! `bounty_board-errors.log` (WARNING and up), every line with milliseconds and the thread name, and the user's
//! home folder written as `~` wherever it appears, so a shared log doesn't carry the Windows user name.
//!
//! Bounty Board's own targets (`bounty_board::…`) log at INFO, or at DEBUG while the Detailed log switch is on
//! ([`follow_detailed_log`]), or at whatever `LOG_LEVEL` says, which the switch then leaves alone (a value that names
//! no level is ignored with a warning); every other crate reaches the files at WARNING and up. Panics are logged by
//! [`crate::crash_hooks`], installed as the log opens.

mod layer;
mod line;
mod rotating;

#[cfg(test)]
mod tests;

use bounty_board_settings::{Settings, SettingsRepository};
use std::{
    io,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};
use tracing_subscriber::{
    EnvFilter, Registry, layer::SubscriberExt, reload, util::SubscriberInitExt,
};

pub use layer::PythonLog;
pub use rotating::RotatingFile;

pub const LEVEL_ENV: &str = "LOG_LEVEL";
pub const MAIN_LOG: &str = "bounty_board.log";
pub const ERRORS_LOG: &str = "bounty_board-errors.log";
pub const MAX_BYTES: u64 = 5_000_000;
pub const BACKUPS: u32 = 3;
const TARGET: &str = "bounty_board::logging";

/// The level of the log the app writes to, once it is open.
static SWITCH: Mutex<LevelSwitch> = Mutex::new(LevelSwitch {
    changes: None,
    level: "info",
});

/// A level `LOG_LEVEL` may name, in Python's words, with what tracing calls it.
const LEVELS: [(&str, &str); 8] = [
    ("CRITICAL", "error"),
    ("FATAL", "error"),
    ("ERROR", "error"),
    ("WARNING", "warn"),
    ("WARN", "warn"),
    ("INFO", "info"),
    ("DEBUG", "debug"),
    ("NOTSET", "trace"),
];

/// What `LOG_LEVEL` asked for: nothing, a level, or a value that names none.
#[derive(Debug, PartialEq, Eq)]
pub enum Asked {
    Nothing,
    Level {
        python: String,
        tracing: &'static str,
    },
    Unknown(String),
}

/// Read `LOG_LEVEL` as the Python app does: trimmed, any case.
pub fn asked_level(value: Option<&str>) -> Asked {
    let value = value.unwrap_or_default().trim().to_uppercase();
    if value.is_empty() {
        return Asked::Nothing;
    }
    match LEVELS.iter().find(|(python, _)| *python == value) {
        Some((python, tracing)) => Asked::Level {
            python: (*python).to_owned(),
            tracing,
        },
        None => Asked::Unknown(value),
    }
}

/// The filter: Bounty Board's targets at `level`, everything else at WARNING.
pub fn filter(level: &str) -> EnvFilter {
    EnvFilter::new(format!("warn,bounty_board={level}"))
}

/// What `LOG_LEVEL` asks of this run.
pub fn asked() -> Asked {
    asked_level(std::env::var(LEVEL_ENV).ok().as_deref())
}

/// The level Bounty Board's own targets start at: the one `LOG_LEVEL` names, else INFO.
pub fn starting_level(asked: &Asked) -> &'static str {
    match asked {
        Asked::Level { tracing, .. } => tracing,
        Asked::Nothing | Asked::Unknown(_) => "info",
    }
}

/// The app's subscriber: `log` behind the filter at `level`, and the handle that changes that filter.
fn subscriber(
    level: &str,
    log: PythonLog,
) -> (
    impl tracing::Subscriber + Send + Sync + 'static,
    reload::Handle<EnvFilter, Registry>,
) {
    let (filter, changes) = reload::Layer::new(filter(level));
    (
        tracing_subscriber::registry().with(filter).with(log),
        changes,
    )
}

/// Start logging to the console and to the two files in `folder`. Returns what `LOG_LEVEL` asked for.
pub fn init(folder: &Path) -> io::Result<Asked> {
    let asked = asked();
    let level = starting_level(&asked);
    let log = PythonLog::open(folder, std::env::home_dir())?;
    let (subscriber, changes) = subscriber(level, log);
    subscriber.try_init().map_err(io::Error::other)?;
    let mut switch = SWITCH.lock().unwrap_or_else(PoisonError::into_inner);
    if switch.changes.is_some() {
        tracing::error!(target: TARGET, "the log was opened twice: the Detailed log switch changes the first one only");
    } else {
        switch.changes = Some(changes);
    }
    switch.level = level;
    drop(switch);
    crate::crash_hooks::install();
    if let Asked::Unknown(value) = &asked {
        tracing::warn!(target: "bounty_board::logging", "{LEVEL_ENV}={value} names no log level; using INFO");
    }
    Ok(asked)
}

/// The level Bounty Board's own targets log at, and what changes it while the app runs.
pub struct LevelSwitch {
    /// None until the log is open: the level is still noted, and the lines say so.
    changes: Option<reload::Handle<EnvFilter, Registry>>,
    level: &'static str,
}

impl LevelSwitch {
    /// What tracing calls the level Bounty Board's own targets log at.
    pub fn level(&self) -> &'static str {
        self.level
    }

    /// Bounty Board's own targets at DEBUG while the Detailed log switch of `settings` is on, else at INFO, unless
    /// `LOG_LEVEL` set the level (`asked`); each change is marked in the log, at INFO, where it shows whichever way it
    /// goes, and nothing is written when the level stays.
    pub fn apply(&mut self, settings: &Settings, asked: &Asked) {
        let detailed = settings.debug_log;
        if matches!(asked, Asked::Level { .. }) {
            return;
        }
        let wanted = if detailed { "debug" } else { "info" };
        if self.level == wanted {
            return;
        }
        if !detailed {
            tracing::info!(target: TARGET, "detailed log off");
        }
        if let Some(changes) = &self.changes
            && let Err(error) = changes.reload(filter(wanted))
        {
            tracing::error!(target: TARGET, "the log level couldn't be changed to {wanted}: {error}");
            return;
        }
        self.level = wanted;
        if detailed {
            tracing::info!(target: TARGET, "detailed log on");
        }
    }
}

/// [`LevelSwitch::apply`] to the app's log, with what `LOG_LEVEL` asks of this run.
pub fn apply_level(settings: &Settings) {
    let mut switch = SWITCH.lock().unwrap_or_else(PoisonError::into_inner);
    switch.apply(settings, &asked());
}

/// What tracing calls the level Bounty Board's own targets log at now.
pub fn level() -> &'static str {
    SWITCH
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .level()
}

/// Apply the Detailed log switch now (a saved "on" holds from the start) and whenever it changes.
pub fn follow_detailed_log(settings: &Arc<dyn SettingsRepository>) {
    apply_level(&settings.current());
    settings.subscribe(Box::new(apply_level));
}
