/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.175074
+ Revised: 	2026/12/15 10:34:28.393006
*/

//! The layer that writes each event, formatted once, to the console and the two files.

use super::{
    BACKUPS, ERRORS_LOG, MAIN_LOG, MAX_BYTES,
    line::{self, Home},
    rotating::RotatingFile,
};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::{Layer, layer::Context};

pub struct PythonLog {
    main: Mutex<RotatingFile>,
    errors: Mutex<RotatingFile>,
    home: Option<Home>,
    /// Whether a file has failed to take a line: said once on the console, not for every line after.
    failed: Mutex<bool>,
}

impl PythonLog {
    /// The two files in `folder`; `home` is the folder written as `~`.
    pub fn open(folder: &Path, home: Option<PathBuf>) -> io::Result<Self> {
        Ok(Self {
            main: Mutex::new(RotatingFile::open(
                folder.join(MAIN_LOG),
                MAX_BYTES,
                BACKUPS,
            )?),
            errors: Mutex::new(RotatingFile::open(
                folder.join(ERRORS_LOG),
                MAX_BYTES,
                BACKUPS,
            )?),
            home: home.as_deref().and_then(Home::new),
            failed: Mutex::new(false),
        })
    }

    /// The finished line for an event, home folder hidden.
    pub fn line(&self, event: &Event<'_>) -> String {
        let thread = std::thread::current();
        let text = line::format(
            &jiff::ZonedDateTime::now(),
            thread.name().unwrap_or("<unnamed>"),
            event,
        );
        let text = self
            .home
            .as_ref()
            .map_or(text.clone(), |home| home.tilde(&text));
        text + "\n"
    }

    fn write(&self, file: &Mutex<RotatingFile>, bytes: &[u8]) {
        let written = file
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .write_line(bytes);
        if let Err(error) = written {
            let mut failed = self
                .failed
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !*failed {
                *failed = true;
                // Logging it would come back here: the console is the one place left to say it.
                let _ = writeln!(
                    io::stderr(),
                    "Bounty Board couldn't write its log file: {error}"
                );
            }
        }
    }
}

impl<S: Subscriber> Layer<S> for PythonLog {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        let line = self.line(event);
        let _ = io::stderr().write_all(line.as_bytes());
        self.write(&self.main, line.as_bytes());
        if *event.metadata().level() <= Level::WARN {
            self.write(&self.errors, line.as_bytes());
        }
    }
}
