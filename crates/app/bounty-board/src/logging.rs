/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.135229
+ Revised: 	2026/12/20 11:52:10.235511
*/

//! Logging as the Python app does it (`bootstrap/logging_setup.py`), so the log folder reads the same after
//! the update: the console and two rotating files in `<data>/logs`, `bounty_board.log` (everything) and
//! `bounty_board-errors.log` (WARNING and up), every line with milliseconds and the thread name, and the user's
//! home folder written as `~` wherever it appears, so a shared log doesn't carry the Windows user name.
//!
//! Bounty Board's own targets (`bounty_board::…`) log at INFO, or at whatever `LOG_LEVEL` says (a value that
//! names no level is ignored with a warning); every other crate reaches the files at WARNING and up. A panic on
//! any thread is logged before the default handling.

mod layer;
mod line;
mod panic;
mod rotating;

#[cfg(test)]
mod tests;

use std::{io, path::Path};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

pub use layer::PythonLog;
pub use rotating::RotatingFile;

pub const LEVEL_ENV: &str = "LOG_LEVEL";
pub const MAIN_LOG: &str = "bounty_board.log";
pub const ERRORS_LOG: &str = "bounty_board-errors.log";
pub const MAX_BYTES: u64 = 5_000_000;
pub const BACKUPS: u32 = 3;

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

/// Start logging to the console and to the two files in `folder`. Returns what `LOG_LEVEL` asked for.
pub fn init(folder: &Path) -> io::Result<Asked> {
    let asked = asked();
    let level = match &asked {
        Asked::Level { tracing, .. } => tracing,
        Asked::Nothing | Asked::Unknown(_) => "info",
    };
    let log = PythonLog::open(folder, std::env::home_dir())?;
    tracing_subscriber::registry()
        .with(filter(level))
        .with(log)
        .try_init()
        .map_err(io::Error::other)?;
    panic::install();
    if let Asked::Unknown(value) = &asked {
        tracing::warn!(target: "bounty_board::logging", "{LEVEL_ENV}={value} names no log level; using INFO");
    }
    Ok(asked)
}
