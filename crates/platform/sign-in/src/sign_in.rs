/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.277304
+ Revised: 	2026/12/16 03:56:14.093059
*/

//! [`SignInWindow`] as a window of the app's own (the Python `AppSignInWindow`): the TCG+ site in a frameless
//! WebView2 window under a slim title bar in the app's colours, with a drag area and a close button.
//!
//! To sign in ([`SignInWindow::capture`]), the user signs in there as on the real site, Bandai Namco ID included: it
//! is the real site in a real browser engine. The app only adds its title bar, turns down TCG+'s cookie banner
//! (OneTrust "Reject All", banner never shown) and reads the `userToken` TCG+ keeps in local storage, once a second,
//! until it appears.
//!
//! To do something on the site for a signed-in player ([`SignInWindow::visit`]: cancelling an entry TCG+ won't take
//! from the app), the player's token goes into that local storage before the page opens, so the site is signed in
//! as them. The window stays until the user closes it, and the token the site holds by then comes back (the site
//! may have renewed it). Every call the site makes to its API that changes something (not a GET) is written to the
//! window's log: method, path and status, never a header, a body or an answer.
//!
//! The window runs in a child process of the app ([`crate::process`]). It hands the token back on its output; the
//! profile folder, the window's look and, for a visit, the token and page come in its settings. Errors come back
//! the same way; the child's own log lines go to `sign-in-window.log`. Tokens are never logged.

use crate::TARGET;
use crate::child::look::Look;
use crate::child::site::Site;
use crate::process::{
    Listen, MAX_MESSAGE, Outcome, Shared, Spawner, SystemSpawner, WindowLog, end, file_name,
    listen, locked, reader, start,
};
use bounty_board_core::stop::StopSignal;
use bounty_board_entries::{Area, SignInWindow, SignInWindowError};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const WHAT: &str = "TCG+ window";

/// The command that starts the window's process (the app with [`crate::child::SIGN_IN`]).
pub type Command = Arc<dyn Fn() -> Vec<String> + Send + Sync>;
/// The window's look, read when a window opens.
pub type LookOf = Arc<dyn Fn() -> Look + Send + Sync>;

/// How the window is run: how often it is looked at, how long it gets to close, which site and how it shows.
#[derive(Clone)]
pub struct Options {
    pub spawner: Arc<dyn Spawner>,
    pub poll: Duration,
    pub quit: Duration,
    /// The site; the real TCG+ when `None`.
    pub site: Option<Site>,
    /// Every request off this computer refused (the tests).
    pub local_only: bool,
    /// Composed but never on screen (the tests).
    pub cloaked: bool,
    /// How often the window looks for the token; a second when `None`.
    pub tick: Option<Duration>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            spawner: Arc::new(SystemSpawner),
            poll: Duration::from_millis(500),
            quit: Duration::from_secs(5),
            site: None,
            local_only: false,
            cloaked: false,
            tick: None,
        }
    }
}

/// The TCG+ window.
pub struct AppSignInWindow {
    command: Command,
    look: LookOf,
    storage: PathBuf,
    log_file: PathBuf,
    options: Options,
    /// Held while a window is open: one at a time.
    busy: Mutex<()>,
    closing: StopSignal,
    process: Shared,
}

impl AppSignInWindow {
    /// `command` starts the app with [`crate::child::SIGN_IN`]; `look` is read when a window opens.
    pub fn new(command: Command, look: LookOf, storage: PathBuf, log_file: PathBuf) -> Self {
        Self {
            command,
            look,
            storage,
            log_file,
            options: Options::default(),
            busy: Mutex::new(()),
            closing: StopSignal::new(),
            process: Arc::new(Mutex::new(None)),
        }
    }

    /// The same window, run as `options` say.
    #[must_use]
    pub fn with_options(self, options: Options) -> Self {
        Self { options, ..self }
    }

    /// Opens a window with `extra` settings and waits for the token it sends; `None` when it sends none.
    fn show(
        &self,
        extra: Option<Value>,
        over: Option<Area>,
    ) -> Result<Option<String>, SignInWindowError> {
        let Ok(_busy) = self.busy.try_lock() else {
            return Err(SignInWindowError(
                "a TCG+ window is already open".to_owned(),
            ));
        };
        self.closing.clear();
        let visiting = extra.is_some();
        let messages = self.open(self.config(extra, over))?;
        tracing::info!(target: TARGET, "{} opened", if visiting { "TCG+ visit window" } else { "TCG+ sign-in window" });
        let closing = self.closing.clone();
        let stop = move || closing.is_set();
        let how = Listen {
            poll: self.options.poll,
            stop: &stop,
            what: WHAT,
        };
        let outcome = listen(&self.process, &messages, &how);
        if let Some(mut child) = locked(&self.process).take() {
            end(child.as_mut(), self.options.quit, WHAT); // the window clears the session, then closes
        }
        self.token_of(outcome)
    }

    fn config(&self, visit: Option<Value>, over: Option<Area>) -> Value {
        let mut config = json!({
            "storage": self.storage,
            "look": (self.look)(),
            "over": over.map(|a| [a.left, a.top, a.width, a.height]),
            "local_only": self.options.local_only,
            "cloaked": self.options.cloaked,
        });
        if let Some(visit) = visit {
            config["visit"] = visit;
        }
        if let Some(site) = &self.options.site {
            config["site"] = json!(site);
        }
        if let Some(tick) = self.options.tick {
            config["tick_ms"] = json!(tick.as_millis());
        }
        config
    }

    fn open(
        &self,
        config: Value,
    ) -> Result<std::sync::mpsc::Receiver<crate::process::Message>, SignInWindowError> {
        let failed = |error: std::io::Error| {
            SignInWindowError(format!("could not start the TCG+ window: {error}"))
        };
        let command = (self.command)();
        let mut child = start(
            &*self.options.spawner,
            &command,
            &config,
            WindowLog::new(&self.log_file),
        )
        .map_err(failed)?;
        let output = child.take_output();
        *locked(&self.process) = Some(child);
        let messages = output
            .ok_or_else(|| std::io::Error::other("the window has no output"))
            .and_then(|output| reader(output, WHAT, MAX_MESSAGE));
        messages.map_err(|error| {
            if let Some(mut child) = locked(&self.process).take() {
                end(child.as_mut(), Duration::ZERO, WHAT);
            }
            failed(error)
        })
    }

    /// The token the window sent; `None` when it closed without one or [`SignInWindow::close`] was called.
    fn token_of(&self, outcome: Option<Outcome>) -> Result<Option<String>, SignInWindowError> {
        let message = match outcome {
            None => {
                tracing::info!(target: TARGET, "TCG+ window closed by the app");
                return Ok(None);
            }
            Some(Outcome::Exited(0)) => return Ok(None),
            Some(Outcome::Exited(code)) => {
                let log = file_name(&self.log_file);
                return Err(SignInWindowError(format!(
                    "the TCG+ window stopped (exit code {code}, see {log})"
                )));
            }
            Some(Outcome::Message(message)) => message,
        };
        if let Some(error) = message.get("error").filter(|e| truthy(e)) {
            return Err(SignInWindowError(format!(
                "the TCG+ window failed: {}",
                text_of(error)
            )));
        }
        let token = message
            .get("token")
            .filter(|t| truthy(t))
            .map(text_of)
            .unwrap_or_default();
        let token = bounty_board_core::text::strip(&token);
        Ok((!token.is_empty()).then(|| token.to_owned()))
    }
}

/// Python's truth of a JSON value.
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python's `str()` of a JSON value.
pub(crate) fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

impl SignInWindow for AppSignInWindow {
    fn capture(&self, over: Option<Area>) -> Result<Option<String>, SignInWindowError> {
        let token = self.show(None, over)?;
        if token.is_none() {
            tracing::info!(target: TARGET, "TCG+ sign-in window closed before signing in");
        } else {
            tracing::info!(target: TARGET, "TCG+ sign-in read from the window");
        }
        Ok(token)
    }

    fn visit(
        &self,
        token: &str,
        url: &str,
        over: Option<Area>,
    ) -> Result<Option<String>, SignInWindowError> {
        let held = self.show(Some(json!({"token": token, "url": url})), over)?;
        tracing::info!(target: TARGET, "TCG+ window on {url} closed");
        Ok(held)
    }

    fn close(&self) {
        self.closing.set();
        if let Some(child) = locked(&self.process).as_mut() {
            end(child.as_mut(), Duration::ZERO, WHAT);
        }
    }
}
