/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.178455
+ Revised: 	2026/12/23 15:00:24.345014
*/

//! The hidden page reader (the Python `adapters/page_window.py`): reads a web page in a hidden WebView2 window, for
//! shops whose bot wall turns away scripted visitors (Tixr uses DataDome). The real browser engine runs the wall's
//! checks, so it lets the window through, and the page's HTML comes back once it has loaded and its scripts have had
//! a moment to fill it in. It is the official site's [`Browser`].
//!
//! The window is never shown. It keeps one profile, so the cookie a bot wall hands out on the first visit is sent on
//! later ones. A page still showing a challenge after the load time is an error. One window at a time, each in a
//! child process of the app ([`crate::child::READ_PAGE`]); its own log lines go to `page-window.log`.

use crate::TARGET;
use crate::process::{
    Listen, Outcome, Shared, Spawner, SystemSpawner, WindowLog, end, file_name, listen, locked,
    reader, start,
};
use crate::sign_in::Command;
use bounty_board_core::python::{repr::str_of, values::truthy};
use bounty_board_core::stop::StopSignal;
use bounty_board_http::safe_url;
use bounty_board_official_site::{Browser, BrowserError};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const WHAT: &str = "page window";
/// How long the app waits for the window's answer before ending it.
pub const WAIT_SECONDS: Duration = Duration::from_secs(60);
/// The largest page the window sends.
pub const MAX_PAGE: usize = 16_000_000;

/// How the reader's windows are run.
#[derive(Clone)]
pub struct ReaderOptions {
    pub spawner: Arc<dyn Spawner>,
    pub poll: Duration,
    pub wait: Duration,
    pub quit: Duration,
    /// Every request off this computer refused (the tests).
    pub local_only: bool,
}

impl Default for ReaderOptions {
    fn default() -> Self {
        Self {
            spawner: Arc::new(SystemSpawner),
            poll: Duration::from_millis(500),
            wait: WAIT_SECONDS,
            quit: Duration::from_secs(5),
            local_only: false,
        }
    }
}

/// The page reader.
pub struct PageWindow {
    command: Command,
    storage: PathBuf,
    log_file: PathBuf,
    options: ReaderOptions,
    /// Held while a window is open: one at a time.
    busy: Mutex<()>,
    closing: StopSignal,
    process: Shared,
}

impl PageWindow {
    /// `command` starts the app with [`crate::child::READ_PAGE`].
    pub fn new(command: Command, storage: PathBuf, log_file: PathBuf) -> Self {
        Self {
            command,
            storage,
            log_file,
            options: ReaderOptions::default(),
            busy: Mutex::new(()),
            closing: StopSignal::new(),
            process: Arc::new(Mutex::new(None)),
        }
    }

    #[must_use]
    pub fn with_options(self, options: ReaderOptions) -> Self {
        Self { options, ..self }
    }

    /// Where its browser keeps its data.
    pub fn storage(&self) -> &Path {
        &self.storage
    }

    /// The log its process writes.
    pub fn log_file(&self) -> &Path {
        &self.log_file
    }

    /// The command line its process is started with.
    pub fn command_line(&self) -> Vec<String> {
        (self.command)()
    }

    /// Ends the open window, if any, and refuses further reads.
    pub fn close(&self) {
        self.closing.set();
        if let Some(child) = locked(&self.process).as_mut() {
            end(child.as_mut(), Duration::ZERO, WHAT);
        }
    }

    fn run(&self, url: &str) -> Result<Option<Outcome>, BrowserError> {
        let config = json!({
            "storage": self.storage,
            "url": url,
            "local_only": self.options.local_only,
        });
        let failed = |error: std::io::Error| {
            BrowserError(format!("could not start the page window: {error}"))
        };
        let mut child = start(
            &*self.options.spawner,
            &(self.command)(),
            &config,
            WindowLog::new(&self.log_file),
        )
        .map_err(failed)?;
        let output = child.take_output();
        *locked(&self.process) = Some(child);
        let messages = output
            .ok_or_else(|| std::io::Error::other("the window has no output"))
            .and_then(|output| reader(output, WHAT, MAX_PAGE));
        let outcome = messages.map_err(failed).map(|messages| {
            let deadline = Instant::now() + self.options.wait;
            let closing = self.closing.clone();
            let stop = move || closing.is_set() || Instant::now() > deadline;
            let how = Listen {
                poll: self.options.poll,
                stop: &stop,
                what: WHAT,
            };
            listen(&self.process, &messages, &how)
        });
        if let Some(mut child) = locked(&self.process).take() {
            end(child.as_mut(), self.options.quit, WHAT); // the window closes itself once it has answered
        }
        outcome
    }
}

impl Browser for PageWindow {
    /// The page's HTML as the browser engine has it.
    fn read(&self, url: &str) -> Result<String, BrowserError> {
        let outcome = {
            let _busy = locked(&self.busy);
            if self.closing.is_set() {
                return Err(BrowserError("the app is closing".to_owned()));
            }
            self.run(url)?
        };
        let message = match outcome {
            None if self.closing.is_set() => {
                return Err(BrowserError("the app is closing".to_owned()));
            }
            None => {
                let seconds = crate::child::reader::python_g(self.options.wait.as_secs_f64());
                return Err(BrowserError(format!("no answer in {seconds} s")));
            }
            Some(Outcome::Exited(code)) => {
                let log = file_name(&self.log_file);
                return Err(BrowserError(format!(
                    "the page window stopped (exit code {code}, see {log})"
                )));
            }
            Some(Outcome::Message(message)) => message,
        };
        if let Some(error) = message.get("error").filter(|e| truthy(e)) {
            return Err(BrowserError(str_of(error)));
        }
        let page = message.get("html").map(str_of).unwrap_or_default();
        let characters = page.chars().count();
        tracing::info!(target: TARGET, "read {} in the page window ({characters} characters)", safe_url(url));
        Ok(page)
    }
}
